use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::protocolo::Parte;
use crate::{Falha, Identidade, Vetor};

const RECEITA: u32 = 3;
const FORMATO: u32 = 2;
const ESPERA: Duration = Duration::from_secs(5);

pub(crate) type Resumo = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Lugar {
    pub item: Identidade,
    pub parte: Parte,
}

pub(crate) trait Armazem: Send {
    fn ler_todos(&self, receber: &mut dyn FnMut(Lugar, Vetor)) -> Result<(), Falha>;
    fn ler(&self, lugar: Lugar) -> Result<Option<Vetor>, Falha>;
    fn resumo(&self, lugar: Lugar) -> Result<Option<Resumo>, Falha>;
    fn gravar(&mut self, lugar: Lugar, resumo: Resumo, vetor: &Vetor) -> Result<(), Falha>;
    fn apagar(&mut self, lugares: &[Lugar]) -> Result<(), Falha>;
}

pub(crate) struct Vetores {
    conexao: Connection,
}

impl Vetores {
    pub fn abrir(biblioteca: &Path) -> Result<Self, Falha> {
        Ok(Self {
            conexao: conectar(biblioteca)?,
        })
    }
}

impl Armazem for Vetores {
    fn ler_todos(&self, receber: &mut dyn FnMut(Lugar, Vetor)) -> Result<(), Falha> {
        let mut consulta = self
            .conexao
            .prepare("SELECT item, parte, numeros FROM vetor WHERE receita = ?1")?;
        let mut linhas = consulta.query([RECEITA])?;
        while let Some(linha) = linhas.next()? {
            let lugar = Lugar {
                item: Identidade::from(linha.get::<_, [u8; 16]>(0)?),
                parte: Parte::do_codigo(linha.get(1)?),
            };
            receber(lugar, Vetor::de_bytes(linha.get(2)?));
        }
        Ok(())
    }

    fn ler(&self, lugar: Lugar) -> Result<Option<Vetor>, Falha> {
        let bytes = self
            .conexao
            .prepare_cached(
                "SELECT numeros FROM vetor WHERE item = ?1 AND parte = ?2 AND receita = ?3",
            )?
            .query_row(
                params![lugar.item.bytes(), lugar.parte.codigo(), RECEITA],
                |linha| linha.get(0),
            )
            .optional()?;
        Ok(bytes.map(Vetor::de_bytes))
    }

    fn resumo(&self, lugar: Lugar) -> Result<Option<Resumo>, Falha> {
        Ok(self
            .conexao
            .prepare_cached(
                "SELECT resumo FROM vetor WHERE item = ?1 AND parte = ?2 AND receita = ?3",
            )?
            .query_row(
                params![lugar.item.bytes(), lugar.parte.codigo(), RECEITA],
                |linha| linha.get(0),
            )
            .optional()?)
    }

    fn gravar(&mut self, lugar: Lugar, resumo: Resumo, vetor: &Vetor) -> Result<(), Falha> {
        self.conexao
            .prepare_cached(
                "INSERT OR REPLACE INTO vetor (item, parte, receita, resumo, numeros)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![
                lugar.item.bytes(),
                lugar.parte.codigo(),
                RECEITA,
                resumo,
                vetor.em_bytes()
            ])?;
        Ok(())
    }

    fn apagar(&mut self, lugares: &[Lugar]) -> Result<(), Falha> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for lugar in lugares {
            transacao
                .prepare_cached("DELETE FROM vetor WHERE item = ?1 AND parte = ?2")?
                .execute(params![lugar.item.bytes(), lugar.parte.codigo()])?;
        }
        transacao.commit()?;
        Ok(())
    }
}

pub(crate) fn conectar(biblioteca: &Path) -> Result<Connection, Falha> {
    let mut conexao = Connection::open(biblioteca.join("vetores.db"))?;
    conexao.busy_timeout(ESPERA)?;
    conexao.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA cache_size = -2048;
         PRAGMA mmap_size = 0;",
    )?;
    preparar_tabelas(&mut conexao)?;
    Ok(conexao)
}

fn preparar_tabelas(conexao: &mut Connection) -> Result<(), Falha> {
    let transacao = conexao.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let formato: u32 = transacao.query_row("PRAGMA user_version", [], |linha| linha.get(0))?;
    if formato != FORMATO {
        transacao.execute_batch(&format!(
            "DROP TABLE IF EXISTS vetor;
             DROP TABLE IF EXISTS pendente;
             DROP TABLE IF EXISTS danificado;
             CREATE TABLE vetor (
                 item BLOB NOT NULL,
                 parte INTEGER NOT NULL,
                 receita INTEGER NOT NULL,
                 resumo BLOB NOT NULL,
                 numeros BLOB NOT NULL,
                 PRIMARY KEY (item, parte)
             ) STRICT;
             CREATE TABLE pendente (
                 numero INTEGER PRIMARY KEY AUTOINCREMENT,
                 item BLOB NOT NULL,
                 parte INTEGER NOT NULL,
                 conteudo TEXT NOT NULL,
                 tentativas INTEGER NOT NULL DEFAULT 0,
                 UNIQUE (item, parte)
             ) STRICT;
             CREATE TABLE danificado (
                 item BLOB NOT NULL,
                 parte INTEGER NOT NULL,
                 motivo TEXT NOT NULL,
                 PRIMARY KEY (item, parte)
             ) STRICT;
             PRAGMA user_version = {FORMATO};"
        ))?;
    }
    transacao.commit()?;
    Ok(())
}

impl From<rusqlite::Error> for Falha {
    fn from(causa: rusqlite::Error) -> Self {
        Self::Banco(causa.to_string())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::vetor::NUMEROS;

    fn vetor(semente: f32) -> Vetor {
        let numeros: Vec<f32> = (0..NUMEROS).map(|i| (i as f32 * semente).sin()).collect();
        Vetor::novo(&numeros).expect("a onda é um vetor válido")
    }

    fn lugares(vetores: &Vetores) -> Vec<Lugar> {
        let mut lugares = Vec::new();
        vetores
            .ler_todos(&mut |lugar, _| lugares.push(lugar))
            .expect("o banco de teste pode ser lido");
        lugares
    }

    fn aparencia(numero: u8) -> Lugar {
        Lugar {
            item: Identidade::from([numero; 16]),
            parte: Parte::Aparencia,
        }
    }

    #[test]
    fn o_que_foi_gravado_volta_igual_depois_de_reabrir() {
        let pasta = tempfile::tempdir().unwrap();
        let lugar = aparencia(7);
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        vetores.gravar(lugar, [1; 32], &vetor(0.1)).unwrap();
        vetores.gravar(lugar, [2; 32], &vetor(0.2)).unwrap();
        drop(vetores);
        let vetores = Vetores::abrir(pasta.path()).unwrap();
        assert_eq!(vetores.ler(lugar).unwrap(), Some(vetor(0.2)));
        assert_eq!(vetores.resumo(lugar).unwrap(), Some([2; 32]));
        assert_eq!(lugares(&vetores), [lugar]);
    }

    #[test]
    fn aparencia_e_descricao_do_mesmo_item_convivem() {
        let pasta = tempfile::tempdir().unwrap();
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        let foto = aparencia(1);
        let nota = Lugar {
            parte: Parte::Descricao,
            ..foto
        };
        vetores.gravar(foto, [0; 32], &vetor(0.1)).unwrap();
        vetores.gravar(nota, [0; 32], &vetor(0.2)).unwrap();
        vetores.apagar(&[nota, aparencia(9)]).unwrap();
        assert_eq!(lugares(&vetores), [foto]);
    }

    #[test]
    fn vetor_feito_por_outro_modelo_nao_entra_na_comparacao() {
        let pasta = tempfile::tempdir().unwrap();
        let lugar = aparencia(7);
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        vetores.gravar(lugar, [0; 32], &vetor(0.1)).unwrap();
        vetores
            .conexao
            .execute("UPDATE vetor SET receita = 0", [])
            .unwrap();
        assert!(lugares(&vetores).is_empty());
        assert_eq!(vetores.ler(lugar).unwrap(), None);
    }

    #[test]
    fn banco_de_um_formato_antigo_e_refeito() {
        let pasta = tempfile::tempdir().unwrap();
        Connection::open(pasta.path().join("vetores.db"))
            .unwrap()
            .execute_batch("CREATE TABLE vetor (item BLOB PRIMARY KEY, receita, numeros)")
            .unwrap();
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        vetores.gravar(aparencia(1), [0; 32], &vetor(0.1)).unwrap();
        assert_eq!(lugares(&vetores), [aparencia(1)]);
    }
}
