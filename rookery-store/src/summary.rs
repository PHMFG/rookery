use std::fs;
use std::path::Path;

use crate::connection::{caminho_das_miniaturas, caminho_do_banco, usar_sozinho};
use crate::{Erro, Formato, Leitor, Tipo, migration};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resumo {
    pub formato: Formato,
    pub itens: usize,
    pub na_lixeira: usize,
    pub pastas: usize,
    pub etiquetas: usize,
    pub originais: usize,
    pub bytes: u64,
    pub bytes_do_banco: u64,
    pub bytes_das_miniaturas: u64,
    pub por_tipo: Vec<(Tipo, usize)>,
    pub apps: Vec<Visita>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visita {
    pub app: String,
    pub formato: u32,
    pub visto_em: i64,
    pub consegue_abrir: bool,
}

pub fn em_uso(pasta: &Path) -> bool {
    caminho_do_banco(pasta).is_file() && usar_sozinho(pasta).is_err()
}

impl Leitor {
    pub fn resumo(&self) -> Result<Resumo, Erro> {
        let formato = migration::conferir(&self.conexao)?;
        let numero = |sql: &str| -> Result<usize, Erro> {
            Ok(self.conexao.query_row(sql, [], |linha| linha.get(0))?)
        };
        let bytes =
            self.conexao
                .query_row("SELECT ifnull(sum(bytes), 0) FROM conteudo", [], |linha| {
                    linha.get(0)
                })?;
        Ok(Resumo {
            formato,
            itens: numero("SELECT count(*) FROM item WHERE lixeira_em IS NULL")?,
            na_lixeira: numero("SELECT count(*) FROM item WHERE lixeira_em IS NOT NULL")?,
            pastas: numero("SELECT count(*) FROM pasta WHERE lixeira_em IS NULL")?,
            etiquetas: numero("SELECT count(DISTINCT etiqueta) FROM item_etiqueta")?,
            originais: numero("SELECT count(*) FROM conteudo")?,
            bytes,
            bytes_do_banco: tamanho(&caminho_do_banco(self.pasta())),
            bytes_das_miniaturas: tamanho(&caminho_das_miniaturas(self.pasta())),
            por_tipo: self.listar(
                "SELECT tipo, count(*) FROM item JOIN conteudo USING (impressao)
                 WHERE lixeira_em IS NULL AND ?1 GROUP BY tipo ORDER BY 2 DESC, 1",
                true,
                |linha| Ok((Tipo::do_codigo(linha.get(0)?), linha.get(1)?)),
            )?,
            apps: self.listar(
                "SELECT nome, formato, visto_em, formato >= (SELECT minima FROM versao)
                 FROM app WHERE ?1 ORDER BY visto_em DESC, nome",
                true,
                |linha| {
                    Ok(Visita {
                        app: linha.get(0)?,
                        formato: linha.get(1)?,
                        visto_em: linha.get(2)?,
                        consegue_abrir: linha.get(3)?,
                    })
                },
            )?,
        })
    }
}

fn tamanho(caminho: &Path) -> u64 {
    fs::metadata(caminho).map_or(0, |dados| dados.len())
}
