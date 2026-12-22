use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::leitura::{Acao, Leitor, configurar};
use crate::preparo::{Preparado, preparar};
use crate::{Erro, ItemId, migracao, original};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guardado {
    Novo(ItemId),
    Repetido(ItemId),
}

impl Guardado {
    pub const fn item(self) -> ItemId {
        match self {
            Self::Novo(item) | Self::Repetido(item) => item,
        }
    }
}

pub struct Biblioteca {
    conexao: Connection,
    pasta: PathBuf,
}

impl Biblioteca {
    pub fn abrir(pasta: impl Into<PathBuf>) -> Result<Self, Erro> {
        let pasta = pasta.into();
        fs::create_dir_all(&pasta).map_err(Erro::arquivo(&pasta))?;
        let _um_app_por_vez = travar(&pasta)?;
        let mut conexao = Connection::open(pasta.join("rookery.db"))?;
        configurar(&conexao, &pasta)?;
        migracao::atualizar(&mut conexao, &pasta)?;
        conexao.execute_batch(
            "PRAGMA main.journal_mode = WAL;
             PRAGMA miniaturas.journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS miniaturas.miniatura (
                 impressao BLOB PRIMARY KEY NOT NULL,
                 dados BLOB NOT NULL
             ) STRICT",
        )?;
        Ok(Self { conexao, pasta })
    }

    pub fn leitor(&self) -> Result<Leitor, Erro> {
        Leitor::abrir(&self.pasta)
    }

    pub fn preparar(pasta: &Path, origem: &Path) -> Result<Preparado, Erro> {
        preparar(pasta, origem)
    }

    pub fn guardar(&mut self, origem: &Path, app: &str) -> Result<Guardado, Erro> {
        let preparado = preparar(&self.pasta, origem)?;
        let mut guardados = self.registrar([&preparado], app)?;
        guardados.pop().ok_or(Erro::ItemInexistente)
    }

    pub fn registrar<'a>(
        &mut self,
        preparados: impl IntoIterator<Item = &'a Preparado>,
        app: &str,
    ) -> Result<Vec<Guardado>, Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let guardados = preparados
            .into_iter()
            .map(|preparado| registrar_um(&transacao, preparado, app))
            .collect::<Result<_, _>>()?;
        transacao.commit()?;
        Ok(guardados)
    }

    pub fn mandar_para_lixeira(&mut self, item: ItemId) -> Result<(), Erro> {
        self.mudar(
            item,
            Acao::FoiParaLixeira,
            "UPDATE item SET lixeira_em = ?2 WHERE id = ?1 AND lixeira_em IS NULL",
        )
    }

    pub fn trazer_da_lixeira(&mut self, item: ItemId) -> Result<(), Erro> {
        self.mudar(
            item,
            Acao::Voltou,
            "UPDATE item SET lixeira_em = NULL WHERE id = ?1 AND lixeira_em <= ?2",
        )
    }

    pub fn original(&self, item: ItemId) -> Result<PathBuf, Erro> {
        self.conexao
            .query_row(
                "SELECT impressao, extensao FROM item JOIN conteudo USING (impressao) WHERE id = ?1",
                [item],
                |linha| {
                    let extensao: String = linha.get(1)?;
                    Ok(original::caminho(&self.pasta, linha.get(0)?, &extensao))
                },
            )
            .optional()?
            .ok_or(Erro::ItemInexistente)
    }

    fn mudar(&mut self, item: ItemId, acao: Acao, sql: &str) -> Result<(), Erro> {
        let agora = agora();
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if transacao.execute(sql, params![item, agora])? == 0 {
            return Err(Erro::ItemInexistente);
        }
        anotar(&transacao, item, acao, agora)?;
        transacao.commit()?;
        Ok(())
    }
}

fn travar(pasta: &Path) -> Result<File, Erro> {
    let caminho = pasta.join("abertura.lock");
    let trava = File::create(&caminho).map_err(Erro::arquivo(&caminho))?;
    trava.lock().map_err(Erro::arquivo(&caminho))?;
    Ok(trava)
}

fn registrar_um(
    transacao: &Transaction<'_>,
    preparado: &Preparado,
    app: &str,
) -> Result<Guardado, Erro> {
    let agora = agora();
    if let Some(miniatura) = &preparado.imagem {
        transacao
            .prepare_cached(
                "INSERT OR IGNORE INTO miniaturas.miniatura (impressao, dados) VALUES (?1, ?2)",
            )?
            .execute(params![preparado.impressao, miniatura.dados])?;
    }
    let (largura, altura, cor) = preparado.imagem.as_ref().map_or((0, 0, 0), |imagem| {
        (imagem.largura, imagem.altura, imagem.cor)
    });
    let conteudos = transacao
        .prepare_cached(
            "INSERT OR IGNORE INTO conteudo (impressao, extensao, bytes, largura, altura, cor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![
            preparado.impressao,
            preparado.extensao,
            preparado.bytes,
            largura,
            altura,
            cor
        ])?;
    let item = ItemId::novo();
    transacao
        .prepare_cached(
            "INSERT INTO item (id, impressao, nome, origem, guardado_em) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?
        .execute(params![item, preparado.impressao, preparado.nome, app, agora])?;
    anotar(transacao, item, Acao::Guardou, agora)?;
    Ok(if conteudos == 0 {
        Guardado::Repetido(item)
    } else {
        Guardado::Novo(item)
    })
}

fn anotar(transacao: &Transaction<'_>, item: ItemId, acao: Acao, agora: i64) -> Result<(), Erro> {
    transacao
        .prepare_cached("INSERT INTO mudanca (item, acao, em) VALUES (?1, ?2, ?3)")?
        .execute(params![item, acao.codigo(), agora])?;
    Ok(())
}

fn agora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |desde| desde.as_millis() as i64)
}
