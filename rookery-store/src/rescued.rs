use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use image::ImageFormat;
use rusqlite::OptionalExtension;

use crate::backup::pasta_das_copias;
use crate::connection::agora;
use crate::reader::Acao;
use crate::{Biblioteca, Erro, Impressao};

const PASTA_DAS_SALVAS: &str = "miniaturas-sem-original";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MiniaturasSalvas {
    pub pasta: PathBuf,
    pub quantas: usize,
}

impl Biblioteca {
    pub(crate) fn salvar_miniaturas_sem_dono(
        &self,
        soltas: &[Impressao],
    ) -> Result<Option<MiniaturasSalvas>, Erro> {
        if soltas.is_empty() || !self.ja_voltou_de_uma_copia()? {
            return Ok(None);
        }
        let nome = format!("{PASTA_DAS_SALVAS}-{}", agora());
        let pasta = pasta_das_copias(&self.pasta)?.join(nome);
        let mut quantas = 0;
        for impressao in soltas {
            let Some(dados) = self.miniatura_sem_dono(*impressao)? else {
                continue;
            };
            fs::create_dir_all(&pasta).map_err(Erro::arquivo(&pasta))?;
            gravar(
                &pasta.join(format!("{impressao}.{}", extensao(&dados))),
                &dados,
            )?;
            quantas += 1;
        }
        Ok((quantas > 0).then_some(MiniaturasSalvas { pasta, quantas }))
    }

    fn ja_voltou_de_uma_copia(&self) -> Result<bool, Erro> {
        Ok(self.conexao.query_row(
            "SELECT EXISTS (SELECT 1 FROM mudanca WHERE acao = ?1)",
            [Acao::Restaurou.codigo()],
            |linha| linha.get(0),
        )?)
    }

    fn miniatura_sem_dono(&self, impressao: Impressao) -> Result<Option<Vec<u8>>, Erro> {
        Ok(self
            .conexao
            .query_row(
                "SELECT dados FROM miniaturas.miniatura WHERE impressao = ?1
                 AND impressao NOT IN (SELECT impressao FROM conteudo)",
                [impressao],
                |linha| linha.get(0),
            )
            .optional()?)
    }
}

fn extensao(dados: &[u8]) -> &'static str {
    match image::guess_format(dados) {
        Ok(ImageFormat::Png) => "png",
        _ => "jpg",
    }
}

fn gravar(destino: &Path, dados: &[u8]) -> Result<(), Erro> {
    File::create(destino)
        .and_then(|mut arquivo| {
            arquivo.write_all(dados)?;
            arquivo.sync_all()
        })
        .map_err(Erro::arquivo(destino))
}
