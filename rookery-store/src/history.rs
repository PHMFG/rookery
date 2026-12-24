use rusqlite::session::Session;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};

use crate::author::{Author, Channel};
use crate::connection::now;
use crate::reader::ChangeKind;
use crate::{Error, ItemId, Library, migration};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum UndoState {
    Done,
    Undone,
    Stuck,
    Abandoned,
}

impl UndoState {
    pub const fn code(self) -> u8 {
        match self {
            Self::Done => 0,
            Self::Undone => 1,
            Self::Stuck => 2,
            Self::Abandoned => 3,
        }
    }
}

const UNDOABLE_TABLES: [&str; 8] = [
    "item",
    "pasta",
    "etiqueta",
    "item_pasta",
    "item_etiqueta",
    "item_versao",
    "consulta_salva",
    "anotacao",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    Add,
    MoveToTrash,
    RestoreFromTrash,
    Rename,
    SetNote,
    SetRating,
    ReplaceContent,
    AddTags,
    RemoveTag,
    RenameTag,
    CreateFolder,
    EditFolder,
    DeleteFolder,
    RestoreFolder,
    AddToFolder,
    RemoveFromFolder,
    SaveQuery,
    DeleteQuery,
    Repair,
    Merge,
    CreateAnnotation,
    EditAnnotation,
    DeleteAnnotation,
}

impl OperationKind {
    const ALL: [Self; 23] = [
        Self::Add,
        Self::MoveToTrash,
        Self::RestoreFromTrash,
        Self::Rename,
        Self::SetNote,
        Self::SetRating,
        Self::ReplaceContent,
        Self::AddTags,
        Self::RemoveTag,
        Self::RenameTag,
        Self::CreateFolder,
        Self::EditFolder,
        Self::DeleteFolder,
        Self::RestoreFolder,
        Self::AddToFolder,
        Self::RemoveFromFolder,
        Self::SaveQuery,
        Self::DeleteQuery,
        Self::Repair,
        Self::Merge,
        Self::CreateAnnotation,
        Self::EditAnnotation,
        Self::DeleteAnnotation,
    ];

    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Add => 1,
            Self::MoveToTrash => 2,
            Self::RestoreFromTrash => 3,
            Self::Rename => 4,
            Self::SetNote => 5,
            Self::SetRating => 6,
            Self::ReplaceContent => 7,
            Self::AddTags => 8,
            Self::RemoveTag => 9,
            Self::RenameTag => 10,
            Self::CreateFolder => 11,
            Self::EditFolder => 12,
            Self::DeleteFolder => 13,
            Self::RestoreFolder => 14,
            Self::AddToFolder => 15,
            Self::RemoveFromFolder => 16,
            Self::SaveQuery => 17,
            Self::DeleteQuery => 18,
            Self::Repair => 19,
            Self::Merge => 20,
            Self::CreateAnnotation => 21,
            Self::EditAnnotation => 22,
            Self::DeleteAnnotation => 23,
        }
    }

    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Effect {
    #[default]
    Apply,
    DryRun,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UndoMethod {
    ByChanges,
    ByTrash,
}

pub(crate) struct Record<'a> {
    pub transaction: &'a Transaction<'a>,
    pub now: i64,
    pub operation: i64,
}

impl Record<'_> {
    pub fn log_change(&self, item: ItemId, change_kind: ChangeKind) -> Result<(), Error> {
        self.transaction
            .prepare_cached(
                "INSERT INTO mudanca (item, acao, em, operacao) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![item, change_kind.code(), self.now, self.operation])?;
        Ok(())
    }

    pub fn log_organized(&self) -> Result<(), Error> {
        self.log_change(ItemId::from_bytes([0; 16]), ChangeKind::Organized)
    }

    pub fn rebuild_search_text(&self, item: ItemId) -> Result<(), Error> {
        rebuild_search_text(self.transaction, item)
    }
}

impl Library {
    pub fn with_effect(mut self, effect: Effect) -> Self {
        self.effect = effect;
        self
    }

    pub(crate) fn run_operation<T>(
        &mut self,
        kind: OperationKind,
        run: impl FnOnce(&Record<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let method = if kind == OperationKind::Add {
            UndoMethod::ByTrash
        } else {
            UndoMethod::ByChanges
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        abandon_undone_operations(&transaction, &self.author)?;
        let now = now();
        let operation = open_operation(&transaction, &self.author, kind, now)?;
        let record = Record {
            transaction: &transaction,
            now,
            operation,
        };
        let reply = match method {
            UndoMethod::ByTrash => run(&record)?,
            UndoMethod::ByChanges => {
                let (reply, changes) = capture(&transaction, || run(&record))?;
                transaction.execute(
                    "UPDATE operacao SET mudancas = ?2 WHERE numero = ?1",
                    params![operation, changes],
                )?;
                reply
            }
        };
        self.effect.finish(transaction)?;
        self.notify();
        Ok(reply)
    }
}

impl Effect {
    pub(crate) fn finish(self, transaction: Transaction<'_>) -> Result<(), Error> {
        match self {
            Self::Apply => transaction.commit()?,
            Self::DryRun => transaction.rollback()?,
        }
        Ok(())
    }
}

fn abandon_undone_operations(transaction: &Transaction<'_>, author: &Author) -> Result<(), Error> {
    transaction
        .prepare_cached("UPDATE operacao SET desfeita = ?2 WHERE app = ?1 AND desfeita = 1")?
        .execute(params![author.app, UndoState::Abandoned.code()])?;
    Ok(())
}

fn open_operation(
    transaction: &Transaction<'_>,
    author: &Author,
    kind: OperationKind,
    now: i64,
) -> Result<i64, Error> {
    transaction
        .prepare_cached("INSERT INTO operacao (app, porta, gesto, em) VALUES (?1, ?2, ?3, ?4)")?
        .execute(params![
            author.app,
            Channel::code(author.channel),
            kind.code(),
            now
        ])?;
    Ok(transaction.last_insert_rowid())
}

fn capture<T>(
    connection: &Connection,
    run: impl FnOnce() -> Result<T, Error>,
) -> Result<(T, Vec<u8>), Error> {
    let mut session = Session::new(connection)?;
    for table in UNDOABLE_TABLES {
        session.attach(Some(table))?;
    }
    let reply = run()?;
    let mut changes = Vec::new();
    session.changeset_strm(&mut changes)?;
    Ok((reply, changes))
}

pub(crate) const ITEM_SEARCH_TEXT: &str = "simplificar(
    nome || char(10) || nota || char(10) || ifnull(
        (SELECT group_concat(etiqueta.nome, char(10) ORDER BY etiqueta.chave)
         FROM item_etiqueta JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
         WHERE item_etiqueta.item = item.ordem), ''))";

pub(crate) fn rebuild_search_text(connection: &Connection, item: ItemId) -> Result<(), Error> {
    connection
        .prepare_cached(&format!(
            "INSERT INTO texto (item, conteudo)
             SELECT ordem, {ITEM_SEARCH_TEXT} FROM item WHERE id = ?1
             ON CONFLICT (item) DO UPDATE SET conteudo = excluded.conteudo
             WHERE conteudo <> excluded.conteudo"
        ))?
        .execute([item])?;
    Ok(())
}
