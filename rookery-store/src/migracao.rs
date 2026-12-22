use std::fs;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::Erro;

struct Migracao {
    versao: u32,
    minima: u32,
    sql: &'static str,
}

const MIGRACOES: [Migracao; 1] = [Migracao {
    versao: 1,
    minima: 1,
    sql: include_str!("migracoes/1.sql"),
}];

pub(crate) fn atualizar(conexao: &mut Connection, pasta: &Path) -> Result<(), Erro> {
    aplicar(conexao, pasta, &MIGRACOES)
}

fn aplicar(conexao: &mut Connection, pasta: &Path, migracoes: &[Migracao]) -> Result<(), Erro> {
    let conhecida = migracoes.last().map_or(0, |ultima| ultima.versao);
    let (anterior, minima) = versoes(conexao)?;
    if minima > conhecida {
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
    let (presente, _) = versoes(&transacao)?;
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

fn versoes(conexao: &Connection) -> Result<(u32, u32), Erro> {
    let existe = conexao.table_exists(Some("main"), "versao")?;
    if !existe {
        return Ok((0, 0));
    }
    let versoes = conexao
        .query_row("SELECT atual, minima FROM versao", [], |linha| {
            Ok((linha.get(0)?, linha.get(1)?))
        })
        .optional()?;
    Ok(versoes.unwrap_or((0, 0)))
}

fn copiar(conexao: &Connection, pasta: &Path, versao: u32) -> Result<(), Erro> {
    let copias = pasta.join("copias");
    fs::create_dir_all(&copias).map_err(Erro::arquivo(&copias))?;
    let destino = copias.join(format!("rookery-v{versao}.db"));
    if destino.exists() {
        return Ok(());
    }
    conexao.execute("VACUUM main INTO ?1", [destino.to_string_lossy()])?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    const SEGUINTE: Migracao = Migracao {
        versao: 2,
        minima: 1,
        sql: "ALTER TABLE item ADD COLUMN nota TEXT",
    };

    const INCOMPATIVEL: Migracao = Migracao {
        versao: 3,
        minima: 3,
        sql: "ALTER TABLE item ADD COLUMN estrelas INTEGER",
    };

    fn banco(pasta: &Path) -> Connection {
        let mut conexao = Connection::open(pasta.join("rookery.db")).unwrap();
        atualizar(&mut conexao, pasta).unwrap();
        conexao
    }

    #[test]
    fn migrar_deixa_uma_copia_do_banco_anterior() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path());
        let [primeira] = MIGRACOES;
        aplicar(&mut conexao, pasta.path(), &[primeira, SEGUINTE]).unwrap();
        assert_eq!(versoes(&conexao).unwrap(), (2, 1));
        let copia = Connection::open(pasta.path().join("copias/rookery-v1.db")).unwrap();
        assert_eq!(versoes(&copia).unwrap(), (1, 1));
    }

    #[test]
    fn app_anterior_abre_biblioteca_mais_nova_e_compativel() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path());
        let [primeira] = MIGRACOES;
        aplicar(&mut conexao, pasta.path(), &[primeira, SEGUINTE]).unwrap();
        assert!(atualizar(&mut conexao, pasta.path()).is_ok());
        assert_eq!(versoes(&conexao).unwrap(), (2, 1));
    }

    #[test]
    fn app_anterior_recusa_biblioteca_incompativel() {
        let pasta = tempfile::tempdir().unwrap();
        let mut conexao = banco(pasta.path());
        let [primeira] = MIGRACOES;
        aplicar(
            &mut conexao,
            pasta.path(),
            &[primeira, SEGUINTE, INCOMPATIVEL],
        )
        .unwrap();
        let erro = atualizar(&mut conexao, pasta.path()).unwrap_err();
        assert!(matches!(
            erro,
            Erro::AppAntigo {
                biblioteca: 3,
                app: 1
            }
        ));
    }
}
