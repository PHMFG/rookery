use std::collections::HashSet;

use rusqlite::hooks::Action;
use rusqlite::session::{ChangesetItem, ConflictAction, ConflictType, invert_strm};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

use crate::changeset::{self, ChangedRow, TouchedRows, inserted_rows};
use crate::connection::now;
use crate::history::{Record, UndoState};
use crate::reader::ChangeKind;
use crate::{Error, ItemId, Library, OperationKind, migration};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Undo,
    Redo,
}

impl Direction {
    const fn target(self) -> &'static str {
        match self {
            Self::Undo => {
                "SELECT numero, gesto FROM operacao
                 WHERE app = ?1 AND desfeita = 0 AND gesto <> ?2
                 ORDER BY numero DESC LIMIT 1"
            }
            Self::Redo => {
                "SELECT numero, gesto FROM operacao
                 WHERE app = ?1 AND desfeita = 1 AND gesto <> ?2
                 ORDER BY numero LIMIT 1"
            }
        }
    }

    const fn on_success(self) -> UndoState {
        match self {
            Self::Undo => UndoState::Undone,
            Self::Redo => UndoState::Done,
        }
    }

    const fn on_conflict(self) -> UndoState {
        match self {
            Self::Undo => UndoState::Stuck,
            Self::Redo => UndoState::Abandoned,
        }
    }
}

impl Library {
    pub fn undo(&mut self) -> Result<OperationKind, Error> {
        self.step_history(Direction::Undo)
    }

    pub fn redo(&mut self) -> Result<OperationKind, Error> {
        self.step_history(Direction::Redo)
    }

    fn step_history(&mut self, direction: Direction) -> Result<OperationKind, Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        let (number, kind) = find_operation(&transaction, &self.author.app, direction)?;
        let record = Record {
            transaction: &transaction,
            now: now(),
            operation: number,
        };
        transaction.execute_batch("SAVEPOINT virada")?;
        let (state, reply) = match reverse_operation(&record, kind, direction) {
            Ok(()) => (direction.on_success(), Ok(kind)),
            Err(Error::ChangedSince) => {
                transaction.execute_batch("ROLLBACK TO virada")?;
                (direction.on_conflict(), Err(Error::ChangedSince))
            }
            Err(error) => return Err(error),
        };
        transaction.execute_batch("RELEASE virada")?;
        transaction.execute(
            "UPDATE operacao SET desfeita = ?2 WHERE numero = ?1",
            params![number, state.code()],
        )?;
        self.effect.finish(transaction)?;
        self.notify();
        reply
    }
}

fn find_operation(
    transaction: &Transaction<'_>,
    app: &str,
    direction: Direction,
) -> Result<(i64, OperationKind), Error> {
    let found: Option<(i64, u8)> = transaction
        .query_row(
            direction.target(),
            params![app, OperationKind::Repair.code()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    found
        .and_then(|(number, code)| Some((number, OperationKind::from_code(code)?)))
        .ok_or(Error::NothingToUndo)
}

fn reverse_operation(
    record: &Record<'_>,
    kind: OperationKind,
    direction: Direction,
) -> Result<(), Error> {
    if kind == OperationKind::Add {
        return reverse_additions(record, direction);
    }
    let transaction = record.transaction;
    let stored_changes: Option<Vec<u8>> = transaction.query_row(
        "SELECT mudancas FROM operacao WHERE numero = ?1",
        [record.operation],
        |row| row.get(0),
    )?;
    let stored_changes = stored_changes.ok_or(Error::ChangedSince)?;
    if kind == OperationKind::Merge && direction == Direction::Redo {
        require_untouched_items(record)?;
    }
    let rows = changeset::read(&stored_changes)?;
    require_unchanged(record, &rows)?;
    let tagged = items_of_tags(transaction, &rows)?;
    match direction {
        Direction::Redo => apply(transaction, &stored_changes)?,
        Direction::Undo => {
            require_empty_folders(transaction, &rows)?;
            let foreign_tags = ForeignTags::split_off(transaction, &rows)?;
            apply(transaction, &inverted(&stored_changes)?)?;
            foreign_tags.give_back(transaction)?;
        }
    }
    require_whole_tree(transaction)?;
    let change_kind = if kind == OperationKind::ReplaceContent {
        ChangeKind::Replaced
    } else {
        ChangeKind::Changed
    };
    let of_operation = operation_items(transaction, record.operation)?;
    let items: HashSet<ItemId> = of_operation
        .into_iter()
        .chain(tagged)
        .chain(items_of_tags(transaction, &rows)?)
        .collect();
    for item in items {
        record.rebuild_search_text(item)?;
        record.log_change(item, change_kind)?;
    }
    record.log_organized()
}

fn reverse_additions(record: &Record<'_>, direction: Direction) -> Result<(), Error> {
    let (expected, trash, change_kind) = match direction {
        Direction::Undo => ("NULL", Some(record.now), ChangeKind::Trashed),
        Direction::Redo => ("NOT NULL", None, ChangeKind::Restored),
    };
    let in_place: bool = record.transaction.query_row(
        &format!(
            "SELECT NOT EXISTS (
                 SELECT 1 FROM (SELECT DISTINCT item FROM mudanca WHERE operacao = ?1) AS guardado
                 LEFT JOIN item ON item.id = guardado.item AND item.lixeira_em IS {expected}
                 WHERE item.id IS NULL
             )"
        ),
        [record.operation],
        |row| row.get(0),
    )?;
    if !in_place {
        return Err(Error::ChangedSince);
    }
    require_untouched_items(record)?;
    let mut swap = record
        .transaction
        .prepare_cached("UPDATE item SET lixeira_em = ?2 WHERE id = ?1")?;
    for item in operation_items(record.transaction, record.operation)? {
        swap.execute(params![item, trash])?;
        record.log_change(item, change_kind)?;
    }
    Ok(())
}

fn require_untouched_items(record: &Record<'_>) -> Result<(), Error> {
    let touched: bool = record.transaction.query_row(
        "WITH meu (item) AS (SELECT item FROM mudanca WHERE operacao = ?1 AND acao <> ?2)
         SELECT EXISTS (
             SELECT 1 FROM mudanca JOIN operacao ON operacao.numero = mudanca.operacao
             WHERE operacao.numero > ?1 AND operacao.desfeita IN (0, 2)
               AND mudanca.item IN (SELECT item FROM meu)
         ) OR EXISTS (
             SELECT 1 FROM mudanca JOIN operacao ON operacao.numero = mudanca.operacao
             WHERE mudanca.numero > (SELECT max(numero) FROM mudanca WHERE operacao = ?1)
               AND operacao.numero < ?1
               AND operacao.app <> (SELECT app FROM operacao WHERE numero = ?1)
               AND mudanca.item IN (SELECT item FROM meu)
         )",
        params![record.operation, ChangeKind::Organized.code()],
        |row| row.get(0),
    )?;
    if touched {
        Err(Error::ChangedSince)
    } else {
        Ok(())
    }
}

fn operation_items(transaction: &Transaction<'_>, number: i64) -> Result<Vec<ItemId>, Error> {
    let mut query = transaction.prepare(
        "SELECT DISTINCT mudanca.item FROM mudanca JOIN item ON item.id = mudanca.item
         WHERE operacao = ?1",
    )?;
    let items = query
        .query_map([number], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(items)
}

fn require_unchanged(record: &Record<'_>, rows: &[ChangedRow]) -> Result<(), Error> {
    let mine = TouchedRows::of(rows);
    let mut after = record.transaction.prepare(
        "SELECT mudancas FROM operacao
         WHERE numero > ?1 AND desfeita IN (0, 2) AND mudancas IS NOT NULL",
    )?;
    let mut after = after.query([record.operation])?;
    while let Some(other) = after.next()? {
        let other: Vec<u8> = other.get(0)?;
        if mine.intersects(&TouchedRows::of(&changeset::read(&other)?)) {
            return Err(Error::ChangedSince);
        }
    }
    Ok(())
}

fn require_empty_folders(transaction: &Transaction<'_>, rows: &[ChangedRow]) -> Result<(), Error> {
    let mut busy = transaction.prepare_cached(
        "SELECT 1 WHERE EXISTS (SELECT 1 FROM item_pasta WHERE pasta = ?1)
                     OR EXISTS (SELECT 1 FROM pasta WHERE mae = ?1)",
    )?;
    for folder in inserted_rows(rows, "pasta") {
        if busy.exists([folder])? {
            return Err(Error::ChangedSince);
        }
    }
    Ok(())
}

fn require_whole_tree(transaction: &Transaction<'_>) -> Result<(), Error> {
    let any_lost: bool = transaction.query_row(
        "WITH RECURSIVE alcance (id) AS (
             SELECT id FROM pasta WHERE mae IS NULL AND lixeira_em IS NULL
             UNION SELECT pasta.id FROM pasta JOIN alcance ON pasta.mae = alcance.id
             WHERE pasta.lixeira_em IS NULL
         )
         SELECT EXISTS (
             SELECT 1 FROM pasta WHERE lixeira_em IS NULL AND id NOT IN (SELECT id FROM alcance)
         )",
        [],
        |row| row.get(0),
    )?;
    if any_lost {
        Err(Error::ChangedSince)
    } else {
        Ok(())
    }
}

struct ForeignTags {
    tags: Vec<(Vec<u8>, String, String)>,
    links: Vec<(i64, Vec<u8>)>,
}

impl ForeignTags {
    fn split_off(transaction: &Transaction<'_>, rows: &[ChangedRow]) -> Result<Self, Error> {
        let mine: HashSet<(i64, Vec<u8>)> = rows
            .iter()
            .filter(|row| row.table == "item_etiqueta")
            .filter_map(ChangedRow::link)
            .collect();
        let mut foreign_tags = Self {
            tags: Vec::new(),
            links: Vec::new(),
        };
        for tag in inserted_rows(rows, "etiqueta") {
            let links = transaction
                .prepare_cached("SELECT item, etiqueta FROM item_etiqueta WHERE etiqueta = ?1")?
                .query_map([&tag], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            let from_others: Vec<_> = links
                .into_iter()
                .filter(|link| !mine.contains(link))
                .collect();
            if from_others.is_empty() {
                continue;
            }
            foreign_tags.links.extend(from_others);
            foreign_tags.tags.push(transaction.query_row(
                "SELECT id, chave, nome FROM etiqueta WHERE id = ?1",
                [&tag],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?);
        }
        Ok(foreign_tags)
    }

    fn give_back(&self, transaction: &Transaction<'_>) -> Result<(), Error> {
        for (id, key, name) in &self.tags {
            transaction.execute(
                "INSERT INTO etiqueta (id, chave, nome) VALUES (?1, ?2, ?3)",
                params![id, key, name],
            )?;
        }
        for (item, tag) in &self.links {
            transaction.execute(
                "INSERT INTO item_etiqueta (item, etiqueta) VALUES (?1, ?2)",
                params![item, tag],
            )?;
        }
        Ok(())
    }
}

fn items_of_tags(transaction: &Transaction<'_>, rows: &[ChangedRow]) -> Result<Vec<ItemId>, Error> {
    let tags: HashSet<Vec<u8>> = rows
        .iter()
        .filter(|row| row.table == "etiqueta")
        .filter_map(ChangedRow::id_blob)
        .collect();
    let mut query = transaction.prepare_cached(
        "SELECT id FROM item JOIN item_etiqueta ON item_etiqueta.item = item.ordem
         WHERE item_etiqueta.etiqueta = ?1",
    )?;
    let mut items = Vec::new();
    for tag in tags {
        for item in query.query_map([tag], |row| row.get(0))? {
            items.push(item?);
        }
    }
    Ok(items)
}

fn inverted(changes: &[u8]) -> Result<Vec<u8>, Error> {
    let mut input = changes;
    let mut inverse = Vec::new();
    invert_strm(&mut input, &mut inverse)?;
    Ok(inverse)
}

fn apply(transaction: &Transaction<'_>, changes: &[u8]) -> Result<(), Error> {
    let mut input = changes;
    transaction
        .apply_strm(&mut input, None::<fn(&str) -> bool>, decide)
        .map_err(|_| Error::ChangedSince)
}

fn decide(conflict: ConflictType, change: &ChangesetItem) -> ConflictAction {
    let can_proceed = match conflict {
        ConflictType::SQLITE_CHANGESET_NOTFOUND => change
            .op()
            .is_ok_and(|operation| operation.code() == Action::SQLITE_DELETE),
        ConflictType::SQLITE_CHANGESET_CONFLICT => change
            .op()
            .is_ok_and(|operation| operation.table_name() == "etiqueta"),
        _ => false,
    };
    if can_proceed {
        ConflictAction::SQLITE_CHANGESET_OMIT
    } else {
        ConflictAction::SQLITE_CHANGESET_ABORT
    }
}
