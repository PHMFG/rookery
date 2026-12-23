use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::armazem::conectar;
use crate::{Conteudo, Danificado, Falha, Identidade, Novo};

const MAIS_TENTATIVAS: u32 = 3;
const IMAGEM: u8 = 1;
const TEXTO: u8 = 2;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pendente {
    pub numero: i64,
    pub item: Identidade,
    pub conteudo: Conteudo,
}

struct Emprestado {
    numero: i64,
    companhia: Companhia,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Companhia {
    ComOutros,
    Sozinho,
}

pub(crate) struct Fila {
    conexao: Connection,
    emprestados: Vec<Emprestado>,
}

impl Fila {
    pub fn abrir(biblioteca: &Path) -> Result<Self, Falha> {
        let conexao = conectar(biblioteca)?;
        conexao.execute_batch(
            "CREATE TABLE IF NOT EXISTS pendente (
                 numero INTEGER PRIMARY KEY AUTOINCREMENT,
                 item BLOB UNIQUE NOT NULL,
                 tipo INTEGER NOT NULL,
                 titulo TEXT,
                 conteudo TEXT NOT NULL,
                 tentativas INTEGER NOT NULL DEFAULT 0
             ) STRICT;
             CREATE TABLE IF NOT EXISTS danificado (
                 item BLOB PRIMARY KEY NOT NULL,
                 motivo TEXT NOT NULL
             ) STRICT;",
        )?;
        Ok(Self {
            conexao,
            emprestados: Vec::new(),
        })
    }

    pub fn entrar(&mut self, novos: &[Novo]) -> Result<(), Falha> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for Novo { item, conteudo } in novos {
            let (tipo, titulo, texto) = match conteudo {
                Conteudo::Imagem(caminho) => (IMAGEM, None, em_texto(caminho)?),
                Conteudo::Texto { titulo, texto } => (TEXTO, titulo.as_deref(), texto.as_str()),
            };
            transacao
                .prepare_cached("DELETE FROM danificado WHERE item = ?1")?
                .execute([item.bytes()])?;
            transacao
                .prepare_cached(
                    "INSERT OR REPLACE INTO pendente (item, tipo, titulo, conteudo) VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute(params![item.bytes(), tipo, titulo, texto])?;
        }
        transacao.commit()?;
        Ok(())
    }

    pub fn proximo(&mut self) -> Result<Option<Pendente>, Falha> {
        while let Some((pendente, tentativas)) = self.primeiro_livre()? {
            if tentativas >= MAIS_TENTATIVAS {
                self.recusar(&pendente, "a leitura parou no meio várias vezes")?;
                continue;
            }
            let companhia = if tentativas == 0 {
                Companhia::ComOutros
            } else {
                Companhia::Sozinho
            };
            if !self.cabe(companhia) {
                return Ok(None);
            }
            self.conexao
                .prepare_cached(
                    "UPDATE pendente SET tentativas = tentativas + 1 WHERE numero = ?1",
                )?
                .execute([pendente.numero])?;
            self.emprestados.push(Emprestado {
                numero: pendente.numero,
                companhia,
            });
            return Ok(Some(pendente));
        }
        Ok(None)
    }

    fn primeiro_livre(&self) -> Result<Option<(Pendente, u32)>, Falha> {
        let mut consulta = self.conexao.prepare_cached(
            "SELECT numero, item, tipo, titulo, conteudo, tentativas
             FROM pendente ORDER BY numero DESC LIMIT ?1",
        )?;
        for linha in consulta.query_map([self.emprestados.len() + 1], ler_linha)? {
            let (pendente, tentativas) = linha?;
            if !self
                .emprestados
                .iter()
                .any(|emprestado| emprestado.numero == pendente.numero)
            {
                return Ok(Some((pendente, tentativas)));
            }
        }
        Ok(None)
    }

    fn cabe(&self, companhia: Companhia) -> bool {
        self.emprestados.is_empty()
            || companhia == Companhia::ComOutros
                && self
                    .emprestados
                    .iter()
                    .all(|emprestado| emprestado.companhia == Companhia::ComOutros)
    }

    pub fn soltar(&mut self, pendente: &Pendente) {
        self.emprestados
            .retain(|emprestado| emprestado.numero != pendente.numero);
    }

    pub fn devolver(&mut self, pendente: &Pendente) -> Result<(), Falha> {
        self.soltar(pendente);
        self.conexao
            .prepare_cached("UPDATE pendente SET tentativas = tentativas - 1 WHERE numero = ?1")?
            .execute([pendente.numero])?;
        Ok(())
    }

    pub fn ainda_espera(&self, pendente: &Pendente) -> Result<bool, Falha> {
        let achado = self
            .conexao
            .prepare_cached("SELECT 1 FROM pendente WHERE numero = ?1")?
            .query_row([pendente.numero], |_| Ok(()))
            .optional()?;
        Ok(achado.is_some())
    }

    pub fn concluir(&mut self, pendente: &Pendente) -> Result<(), Falha> {
        self.soltar(pendente);
        self.conexao
            .prepare_cached("DELETE FROM pendente WHERE numero = ?1")?
            .execute([pendente.numero])?;
        Ok(())
    }

    pub fn recusar(&mut self, pendente: &Pendente, motivo: &str) -> Result<(), Falha> {
        self.soltar(pendente);
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let saiu =
            transacao.execute("DELETE FROM pendente WHERE numero = ?1", [pendente.numero])?;
        if saiu > 0 {
            transacao.execute(
                "INSERT OR REPLACE INTO danificado (item, motivo) VALUES (?1, ?2)",
                params![pendente.item.bytes(), motivo],
            )?;
        }
        transacao.commit()?;
        Ok(())
    }

    pub fn esquecer(&mut self, itens: &[Identidade]) -> Result<(), Falha> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for item in itens {
            for sql in [
                "DELETE FROM pendente WHERE item = ?1",
                "DELETE FROM danificado WHERE item = ?1",
            ] {
                transacao.prepare_cached(sql)?.execute([item.bytes()])?;
            }
        }
        transacao.commit()?;
        Ok(())
    }

    pub fn conhece(&self, item: Identidade) -> Result<bool, Falha> {
        let achado = self
            .conexao
            .prepare_cached(
                "SELECT 1 FROM pendente WHERE item = ?1
                 UNION ALL SELECT 1 FROM danificado WHERE item = ?1",
            )?
            .query_row([item.bytes()], |_| Ok(()))
            .optional()?;
        Ok(achado.is_some())
    }

    pub fn tamanho(&self) -> Result<usize, Falha> {
        Ok(self
            .conexao
            .query_row("SELECT count(*) FROM pendente", [], |linha| linha.get(0))?)
    }

    pub fn danificados(&self) -> Result<Vec<Danificado>, Falha> {
        let mut consulta = self
            .conexao
            .prepare_cached("SELECT item, motivo FROM danificado ORDER BY item")?;
        let danificados = consulta
            .query_map([], |linha| {
                Ok(Danificado {
                    item: Identidade::from(linha.get::<_, [u8; 16]>(0)?),
                    motivo: linha.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(danificados)
    }
}

fn em_texto(caminho: &Path) -> Result<&str, Falha> {
    caminho
        .to_str()
        .filter(|_| caminho.is_absolute())
        .ok_or_else(|| Falha::Pedido(format!("{} não é um caminho completo", caminho.display())))
}

fn ler_linha(linha: &Row<'_>) -> rusqlite::Result<(Pendente, u32)> {
    let texto: String = linha.get(4)?;
    let conteudo = match linha.get::<_, u8>(2)? {
        IMAGEM => Conteudo::Imagem(PathBuf::from(texto)),
        _ => Conteudo::Texto {
            titulo: linha.get(3)?,
            texto,
        },
    };
    let pendente = Pendente {
        numero: linha.get(0)?,
        item: Identidade::from(linha.get::<_, [u8; 16]>(1)?),
        conteudo,
    };
    Ok((pendente, linha.get(5)?))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn novo(numero: u8) -> Novo {
        Novo {
            item: Identidade::from([numero; 16]),
            conteudo: Conteudo::Imagem(PathBuf::from(format!("/{numero}.png"))),
        }
    }

    fn fila(pasta: &Path, quantos: u8) -> Fila {
        let mut fila = Fila::abrir(pasta).expect("a fila de teste abre");
        fila.entrar(&(1..=quantos).map(novo).collect::<Vec<_>>())
            .expect("a fila de teste recebe itens");
        fila
    }

    fn proximo(fila: &mut Fila) -> Option<Identidade> {
        fila.proximo()
            .expect("a fila de teste pode ser lida")
            .map(|pendente| pendente.item)
    }

    #[test]
    fn os_mais_novos_saem_primeiro_e_cada_um_sai_uma_vez() {
        let pasta = tempfile::tempdir().unwrap();
        let mut fila = fila(pasta.path(), 3);
        assert_eq!(proximo(&mut fila), Some(novo(3).item));
        fila.entrar(&[novo(4)]).unwrap();
        assert_eq!(proximo(&mut fila), Some(novo(4).item));
        assert_eq!(proximo(&mut fila), Some(novo(2).item));
        assert_eq!(proximo(&mut fila), Some(novo(1).item));
        assert_eq!(proximo(&mut fila), None);
    }

    #[test]
    fn so_o_item_que_derruba_o_programa_e_marcado() {
        let pasta = tempfile::tempdir().unwrap();
        let mut primeira = fila(pasta.path(), 3);
        assert_eq!(proximo(&mut primeira), Some(novo(3).item));
        assert_eq!(proximo(&mut primeira), Some(novo(2).item));
        drop(primeira);
        for _ in 1..MAIS_TENTATIVAS {
            let mut caida = Fila::abrir(pasta.path()).unwrap();
            assert_eq!(proximo(&mut caida), Some(novo(3).item));
            assert_eq!(proximo(&mut caida), None);
        }
        let mut fila = Fila::abrir(pasta.path()).unwrap();
        let segundo = fila.proximo().unwrap().unwrap();
        assert_eq!(segundo.item, novo(2).item);
        assert_eq!(proximo(&mut fila), None);
        fila.concluir(&segundo).unwrap();
        assert_eq!(proximo(&mut fila), Some(novo(1).item));
        let danificados = fila.danificados().unwrap();
        assert_eq!(danificados.len(), 1);
        assert_eq!(danificados[0].item, novo(3).item);
    }

    #[test]
    fn devolver_nao_conta_como_tentativa() {
        let pasta = tempfile::tempdir().unwrap();
        let mut fila = fila(pasta.path(), 1);
        for _ in 0..=MAIS_TENTATIVAS {
            let pendente = fila.proximo().unwrap().unwrap();
            fila.devolver(&pendente).unwrap();
        }
        assert!(fila.danificados().unwrap().is_empty());
    }

    #[test]
    fn mandar_de_novo_limpa_a_marca_e_vale_o_conteudo_novo() {
        let pasta = tempfile::tempdir().unwrap();
        let mut fila = fila(pasta.path(), 1);
        let antigo = fila.proximo().unwrap().unwrap();
        fila.recusar(&antigo, "danificado").unwrap();
        fila.entrar(&[novo(1)]).unwrap();
        let recente = fila.proximo().unwrap().unwrap();
        assert!(fila.danificados().unwrap().is_empty());
        assert!(!fila.ainda_espera(&antigo).unwrap());
        assert!(fila.ainda_espera(&recente).unwrap());
    }

    #[test]
    fn caminho_incompleto_e_recusado_na_entrada() {
        let pasta = tempfile::tempdir().unwrap();
        let mut fila = fila(pasta.path(), 0);
        let relativo = Novo {
            conteudo: Conteudo::Imagem("gato.png".into()),
            ..novo(1)
        };
        assert!(matches!(fila.entrar(&[relativo]), Err(Falha::Pedido(_))));
    }
}
