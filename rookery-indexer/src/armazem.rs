use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::{Falha, Identidade, Vetor};

const RECEITA: u32 = 1;
const ESPERA: Duration = Duration::from_secs(5);

pub trait Armazem: Send {
    fn ler_todos(&self, receber: &mut dyn FnMut(Identidade, Vetor)) -> Result<(), Falha>;
    fn ler(&self, item: Identidade) -> Result<Option<Vetor>, Falha>;
    fn gravar(&mut self, item: Identidade, vetor: &Vetor) -> Result<(), Falha>;
    fn apagar(&mut self, itens: &[Identidade]) -> Result<(), Falha>;
}

pub struct Vetores {
    conexao: Connection,
}

impl Vetores {
    pub fn abrir(biblioteca: &Path) -> Result<Self, Falha> {
        let conexao = conectar(biblioteca)?;
        conexao.execute_batch(
            "CREATE TABLE IF NOT EXISTS vetor (
                 item BLOB PRIMARY KEY NOT NULL,
                 receita INTEGER NOT NULL,
                 numeros BLOB NOT NULL
             ) STRICT",
        )?;
        Ok(Self { conexao })
    }
}

impl Armazem for Vetores {
    fn ler_todos(&self, receber: &mut dyn FnMut(Identidade, Vetor)) -> Result<(), Falha> {
        let mut consulta = self
            .conexao
            .prepare("SELECT item, numeros FROM vetor WHERE receita = ?1")?;
        let mut linhas = consulta.query([RECEITA])?;
        while let Some(linha) = linhas.next()? {
            receber(
                Identidade::from(linha.get::<_, [u8; 16]>(0)?),
                Vetor::de_bytes(linha.get(1)?),
            );
        }
        Ok(())
    }

    fn ler(&self, item: Identidade) -> Result<Option<Vetor>, Falha> {
        let bytes = self
            .conexao
            .prepare_cached("SELECT numeros FROM vetor WHERE item = ?1 AND receita = ?2")?
            .query_row(params![item.bytes(), RECEITA], |linha| linha.get(0))
            .optional()?;
        Ok(bytes.map(Vetor::de_bytes))
    }

    fn gravar(&mut self, item: Identidade, vetor: &Vetor) -> Result<(), Falha> {
        self.conexao
            .prepare_cached(
                "INSERT OR REPLACE INTO vetor (item, receita, numeros) VALUES (?1, ?2, ?3)",
            )?
            .execute(params![item.bytes(), RECEITA, vetor.em_bytes()])?;
        Ok(())
    }

    fn apagar(&mut self, itens: &[Identidade]) -> Result<(), Falha> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for item in itens {
            transacao
                .prepare_cached("DELETE FROM vetor WHERE item = ?1")?
                .execute([item.bytes()])?;
        }
        transacao.commit()?;
        Ok(())
    }
}

pub(crate) fn conectar(biblioteca: &Path) -> Result<Connection, Falha> {
    let conexao = Connection::open(biblioteca.join("vetores.db"))?;
    conexao.busy_timeout(ESPERA)?;
    conexao.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA cache_size = -2048;
         PRAGMA mmap_size = 0;",
    )?;
    Ok(conexao)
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

    fn itens(vetores: &Vetores) -> Vec<Identidade> {
        let mut itens = Vec::new();
        vetores
            .ler_todos(&mut |item, _| itens.push(item))
            .expect("o banco de teste pode ser lido");
        itens
    }

    #[test]
    fn o_que_foi_gravado_volta_igual_depois_de_reabrir() {
        let pasta = tempfile::tempdir().unwrap();
        let item = Identidade::from([7; 16]);
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        vetores.gravar(item, &vetor(0.1)).unwrap();
        vetores.gravar(item, &vetor(0.2)).unwrap();
        drop(vetores);
        let vetores = Vetores::abrir(pasta.path()).unwrap();
        assert_eq!(vetores.ler(item).unwrap(), Some(vetor(0.2)));
        assert_eq!(itens(&vetores), [item]);
    }

    #[test]
    fn apagar_tira_so_os_pedidos() {
        let pasta = tempfile::tempdir().unwrap();
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        let [a, b] = [1, 2].map(|numero| Identidade::from([numero; 16]));
        vetores.gravar(a, &vetor(0.1)).unwrap();
        vetores.gravar(b, &vetor(0.2)).unwrap();
        vetores.apagar(&[a, Identidade::from([9; 16])]).unwrap();
        assert_eq!(itens(&vetores), [b]);
    }

    #[test]
    fn vetor_feito_por_outro_modelo_nao_entra_na_comparacao() {
        let pasta = tempfile::tempdir().unwrap();
        let item = Identidade::from([7; 16]);
        let mut vetores = Vetores::abrir(pasta.path()).unwrap();
        vetores.gravar(item, &vetor(0.1)).unwrap();
        vetores
            .conexao
            .execute("UPDATE vetor SET receita = 0", [])
            .unwrap();
        assert!(itens(&vetores).is_empty());
        assert_eq!(vetores.ler(item).unwrap(), None);
    }
}
