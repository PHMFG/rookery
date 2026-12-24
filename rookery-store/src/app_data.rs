use std::fs;
use std::path::PathBuf;

use rusqlite::{TransactionBehavior, params};

use crate::{Biblioteca, Efeito, Erro, ItemId, migration};

const LETRAS_DO_CODIGO: usize = 8;

impl Biblioteca {
    pub fn guardar_dado(&mut self, chave: &str, valor: &[u8]) -> Result<(), Erro> {
        self.gravar_do_app(|transacao, app| {
            transacao.execute(
                "INSERT INTO dado (app, chave, valor) VALUES (?1, ?2, ?3)
                 ON CONFLICT (app, chave) DO UPDATE SET valor = excluded.valor",
                params![app, chave, valor],
            )?;
            Ok(())
        })
    }

    pub fn apagar_dado(&mut self, chave: &str) -> Result<(), Erro> {
        self.gravar_do_app(|transacao, app| {
            transacao.execute(
                "DELETE FROM dado WHERE app = ?1 AND chave = ?2",
                [app, chave],
            )?;
            Ok(())
        })
    }

    pub fn dizer_usos(&mut self, documento: &str, itens: &[ItemId]) -> Result<(), Erro> {
        self.gravar_do_app(|transacao, app| {
            transacao.execute(
                "DELETE FROM uso WHERE app = ?1 AND documento = ?2",
                [app, documento],
            )?;
            let mut inserir = transacao.prepare_cached(
                "INSERT OR IGNORE INTO uso (item, app, documento) VALUES (?1, ?2, ?3)",
            )?;
            for item in itens {
                inserir.execute(params![item, app, documento])?;
            }
            Ok(())
        })
    }

    pub fn pasta_do_app(&self) -> Result<PathBuf, Erro> {
        let pasta = self.pasta.join("apps").join(nome_da_pasta(&self.autor.app));
        fs::create_dir_all(&pasta).map_err(Erro::arquivo(&pasta))?;
        Ok(pasta)
    }

    fn gravar_do_app(
        &mut self,
        gravar: impl FnOnce(&rusqlite::Transaction<'_>, &str) -> Result<(), Erro>,
    ) -> Result<(), Erro> {
        let transacao = self
            .conexao
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::conferir(&transacao)?;
        gravar(&transacao, &self.autor.app)?;
        match self.efeito {
            Efeito::Gravar => transacao.commit()?,
            Efeito::Simular => transacao.rollback()?,
        }
        self.avisar();
        Ok(())
    }
}

fn nome_da_pasta(app: &str) -> String {
    let simples = |letra: char| {
        letra.is_ascii_lowercase() || letra.is_ascii_digit() || matches!(letra, '-' | '.')
    };
    if app.starts_with(|letra: char| letra.is_ascii_lowercase()) && app.chars().all(simples) {
        return app.to_owned();
    }
    let legivel: String = app
        .chars()
        .map(|letra| {
            if letra.is_ascii_alphanumeric() {
                letra.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let codigo = blake3::hash(app.as_bytes()).to_hex();
    format!("{legivel}_{}", &codigo[..LETRAS_DO_CODIGO])
}
