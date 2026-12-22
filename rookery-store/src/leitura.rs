use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::{Erro, ItemId, Ordem};

const ESPERA: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub ordem: Ordem,
    pub largura: u16,
    pub altura: u16,
    pub cor: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Guardou,
    FoiParaLixeira,
    Voltou,
}

impl Acao {
    pub(crate) const fn codigo(self) -> u8 {
        match self {
            Self::Guardou => 1,
            Self::FoiParaLixeira => 2,
            Self::Voltou => 3,
        }
    }

    const fn do_codigo(codigo: u8) -> Option<Self> {
        match codigo {
            1 => Some(Self::Guardou),
            2 => Some(Self::FoiParaLixeira),
            3 => Some(Self::Voltou),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mudanca {
    pub numero: u64,
    pub item: ItemId,
    pub acao: Acao,
}

pub struct Leitor {
    conexao: Connection,
}

impl Leitor {
    pub(crate) fn abrir(pasta: &Path) -> Result<Self, Erro> {
        let conexao = Connection::open_with_flags(
            pasta.join("rookery.db"),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        configurar(&conexao, pasta)?;
        conexao.execute_batch(
            "PRAGMA main.cache_size = -512;
             PRAGMA miniaturas.cache_size = -256;
             PRAGMA query_only = ON;",
        )?;
        Ok(Self { conexao })
    }

    pub fn quantos(&self) -> Result<usize, Erro> {
        let total = self.conexao.query_row(
            "SELECT count(*) FROM item WHERE lixeira_em IS NULL",
            [],
            |linha| linha.get(0),
        )?;
        Ok(total)
    }

    pub fn indice(&self) -> Result<Vec<Entrada>, Erro> {
        let mut entradas = Vec::with_capacity(self.quantos()?);
        let mut consulta = self.conexao.prepare_cached(
            "SELECT item.ordem, largura, altura, cor
             FROM item JOIN conteudo USING (impressao)
             WHERE lixeira_em IS NULL
             ORDER BY item.ordem DESC",
        )?;
        let mut linhas = consulta.query([])?;
        while let Some(linha) = linhas.next()? {
            let [_, vermelho, verde, azul] = linha.get::<_, u32>(3)?.to_be_bytes();
            entradas.push(Entrada {
                ordem: linha.get(0)?,
                largura: linha.get(1)?,
                altura: linha.get(2)?,
                cor: [vermelho, verde, azul],
            });
        }
        Ok(entradas)
    }

    pub fn miniatura(&self, ordem: Ordem) -> Result<Option<Vec<u8>>, Erro> {
        let dados = self
            .conexao
            .prepare_cached(
                "SELECT dados FROM miniaturas.miniatura
                 WHERE impressao = (SELECT impressao FROM item WHERE ordem = ?1)",
            )?
            .query_row(params![ordem], |linha| linha.get(0))
            .optional()?;
        Ok(dados)
    }

    pub fn mudancas_desde(&self, numero: u64) -> Result<Vec<Mudanca>, Erro> {
        let mut consulta = self.conexao.prepare_cached(
            "SELECT numero, item, acao FROM mudanca WHERE numero > ?1 ORDER BY numero",
        )?;
        let linhas = consulta.query_map([numero], |linha| {
            Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?))
        })?;
        let mut mudancas = Vec::new();
        for linha in linhas {
            let (numero, item, codigo) = linha?;
            if let Some(acao) = Acao::do_codigo(codigo) {
                mudancas.push(Mudanca { numero, item, acao });
            }
        }
        Ok(mudancas)
    }
}

pub(crate) fn configurar(conexao: &Connection, pasta: &Path) -> Result<(), Erro> {
    conexao.busy_timeout(ESPERA)?;
    conexao.execute(
        "ATTACH DATABASE ?1 AS miniaturas",
        [caminho_das_miniaturas(pasta).to_string_lossy()],
    )?;
    conexao.execute_batch(
        "PRAGMA main.synchronous = NORMAL;
         PRAGMA miniaturas.synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA main.cache_size = -2048;
         PRAGMA miniaturas.cache_size = -1024;
         PRAGMA mmap_size = 0;",
    )?;
    Ok(())
}

pub(crate) fn caminho_das_miniaturas(pasta: &Path) -> PathBuf {
    pasta.join("miniaturas.db")
}
