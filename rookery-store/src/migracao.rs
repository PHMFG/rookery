use std::path::Path;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::Erro;
use crate::copia::{copiar_banco, pasta_das_copias};

struct Migracao {
    versao: u32,
    minima: u32,
    sql: &'static str,
}

const MIGRACOES: [Migracao; 3] = [
    Migracao {
        versao: 1,
        minima: 1,
        sql: include_str!("migracoes/1.sql"),
    },
    Migracao {
        versao: 2,
        minima: 2,
        sql: include_str!("migracoes/2.sql"),
    },
    Migracao {
        versao: 3,
        minima: 2,
        sql: include_str!("migracoes/3.sql"),
    },
];

pub(crate) const GATILHOS_DA_BUSCA: &str = include_str!("migracoes/gatilhos-da-busca.sql");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Formato {
    pub atual: u32,
    pub minimo: u32,
}

pub(crate) fn formato_conhecido() -> u32 {
    MIGRACOES.last().map_or(0, |ultima| ultima.versao)
}

pub(crate) fn sem_formato(conexao: &Connection) -> Result<bool, Erro> {
    Ok(formato(conexao)?.atual == 0)
}

pub(crate) fn conferir(conexao: &Connection) -> Result<Formato, Erro> {
    let formato = formato(conexao)?;
    if formato.minimo > formato_conhecido() {
        Err(Erro::AppAntigo {
            biblioteca: formato.atual,
            app: formato_conhecido(),
        })
    } else {
        Ok(formato)
    }
}

pub(crate) fn exigir_formato_atual(conexao: &Connection) -> Result<Formato, Erro> {
    let formato = conferir(conexao)?;
    if formato.atual < formato_conhecido() {
        Err(Erro::FormatoAntigo {
            biblioteca: formato.atual,
        })
    } else {
        Ok(formato)
    }
}

pub(crate) fn atualizar(conexao: &mut Connection, pasta: &Path) -> Result<(), Erro> {
    aplicar(conexao, pasta, &MIGRACOES)
}

fn aplicar(conexao: &mut Connection, pasta: &Path, migracoes: &[Migracao]) -> Result<(), Erro> {
    let conhecida = migracoes.last().map_or(0, |ultima| ultima.versao);
    let Formato {
        atual: anterior,
        minimo,
    } = formato(conexao)?;
    if minimo > conhecida {
        return Err(Erro::AppAntigo {
            biblioteca: anterior,
            app: conhecida,
        });
    }
    if anterior >= conhecida {
        return Ok(());
    }
    if anterior > 0 {
        copiar(conexao, pasta, anterior)?;
    }
    let transacao = conexao.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let presente = formato(&transacao)?.atual;
    for migracao in migracoes.iter().filter(|nova| nova.versao > presente) {
        transacao.execute_batch(migracao.sql)?;
        transacao.execute("DELETE FROM versao", [])?;
        transacao.execute(
            "INSERT INTO versao (atual, minima) VALUES (?1, ?2)",
            [migracao.versao, migracao.minima],
        )?;
    }
    transacao.commit()?;
    Ok(())
}

fn formato(conexao: &Connection) -> Result<Formato, Erro> {
    const NENHUM: Formato = Formato {
        atual: 0,
        minimo: 0,
    };
    if !conexao.table_exists(Some("main"), "versao")? {
        return Ok(NENHUM);
    }
    let formato = conexao
        .query_row("SELECT atual, minima FROM versao", [], |linha| {
            Ok(Formato {
                atual: linha.get(0)?,
                minimo: linha.get(1)?,
            })
        })
        .optional()?;
    Ok(formato.unwrap_or(NENHUM))
}

fn copiar(conexao: &Connection, pasta: &Path, versao: u32) -> Result<(), Erro> {
    let destino = pasta_das_copias(pasta)?.join(format!("rookery-v{versao}.db"));
    copiar_banco(conexao, &destino)
}

#[cfg(test)]
mod testes {
    use rusqlite::params;

    use super::*;
    use crate::conexao::ensinar_funcoes;

    const SEGUNDA_VERSAO: &str = include_str!("migracoes/2.sql");

    const ACRESCENTA: Migracao = Migracao {
        versao: 4,
        minima: 2,
        sql: "ALTER TABLE item ADD COLUMN cheiro TEXT",
    };

    const INCOMPATIVEL: Migracao = Migracao {
        versao: 5,
        minima: 5,
        sql: "ALTER TABLE item ADD COLUMN gosto TEXT",
    };

    const QUEBRADA: Migracao = Migracao {
        versao: 4,
        minima: 2,
        sql: "ALTER TABLE item ADD COLUMN cheiro TEXT; INSERT INTO nada VALUES (1)",
    };

    fn banco(pasta: &Path, migracoes: &[Migracao]) -> Connection {
        let mut conexao = Connection::open(pasta.join("rookery.db")).unwrap();
        ensinar_funcoes(&conexao).unwrap();
        aplicar(&mut conexao, pasta, migracoes).unwrap();
        conexao
    }

    fn com(nova: Migracao) -> Vec<Migracao> {
        MIGRACOES.into_iter().chain([nova]).collect()
    }

    fn versoes(conexao: &Connection) -> (u32, u32) {
        let formato = formato(conexao).unwrap();
        (formato.atual, formato.minimo)
    }

    #[test]
    fn biblioteca_da_versao_1_ganha_o_formato_novo_sem_perder_nada() {
        let pasta = tempfile::tempdir().unwrap();
        let [primeira, ..] = MIGRACOES;
        let mut conexao = banco(pasta.path(), &[primeira]);
        for (impressao, extensao, largura) in [
            ([1_u8; 32], "png", 10),
            ([2; 32], "jpg", 0),
            ([3; 32], "mp4", 0),
        ] {
            conexao
                .execute(
                    "INSERT INTO conteudo VALUES (?1, ?2, 10, ?3, ?3, 0)",
                    params![impressao, extensao, largura],
                )
                .unwrap();
            conexao
                .execute(
                    "INSERT INTO item (id, impressao, nome, origem, guardado_em)
                     VALUES (?1, ?1, 'Pássaro.' || ?2, 'teste', 1)",
                    params![impressao, extensao],
                )
                .unwrap();
        }
        atualizar(&mut conexao, pasta.path()).unwrap();
        let mut consulta = conexao
            .prepare("SELECT extensao, tipo, situacao FROM conteudo ORDER BY extensao")
            .unwrap();
        let linhas: Vec<(String, u8, u8)> = consulta
            .query_map([], |linha| {
                Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            linhas,
            [
                ("jpg".to_owned(), 1, 2),
                ("mp4".to_owned(), 2, 1),
                ("png".to_owned(), 1, 0)
            ]
        );
        let achados: u32 = conexao
            .query_row(
                "SELECT count(*) FROM busca WHERE busca MATCH '\"passaro\"'",
                [],
                |linha| linha.get(0),
            )
            .unwrap();
        assert_eq!(achados, 3);
    }

    #[test]
    fn gatilhos_refeitos_sao_os_mesmos_da_migracao() {
        assert!(SEGUNDA_VERSAO.contains(GATILHOS_DA_BUSCA.trim()));
    }

    #[test]
    fn migrar_deixa_uma_copia_do_banco_anterior() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path(), &MIGRACOES);
        aplicar(&mut conexao, pasta.path(), &com(ACRESCENTA)).unwrap();
        assert_eq!(versoes(&conexao), (4, 2));
        let copia = Connection::open(pasta.path().join("copias/rookery-v3.db")).unwrap();
        assert_eq!(versoes(&copia), (3, 2));
    }

    #[test]
    fn migracao_que_falha_no_meio_nao_muda_nada() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path(), &MIGRACOES);
        assert!(aplicar(&mut conexao, pasta.path(), &com(QUEBRADA)).is_err());
        assert_eq!(versoes(&conexao), (3, 2));
        assert!(!conexao.column_exists(None, "item", "cheiro").unwrap());
    }

    #[test]
    fn app_anterior_abre_biblioteca_mais_nova_e_compativel() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path(), &com(ACRESCENTA));
        assert!(atualizar(&mut conexao, pasta.path()).is_ok());
        assert_eq!(versoes(&conexao), (4, 2));
    }

    #[test]
    fn app_anterior_recusa_biblioteca_incompativel() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path(), &com(INCOMPATIVEL));
        for resposta in [
            atualizar(&mut conexao, pasta.path()),
            conferir(&conexao).map(drop),
        ] {
            assert!(matches!(
                resposta,
                Err(Erro::AppAntigo {
                    biblioteca: 5,
                    app: 3
                })
            ));
        }
    }
}
