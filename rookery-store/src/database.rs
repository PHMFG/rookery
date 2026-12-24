use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::connection::{
    ESPERA, abrir_sem_tocar_no_diario, caminho_das_miniaturas, caminho_do_banco, caminho_do_uso,
    esta_danificado, esta_ocupado,
};
use crate::{Erro, migration};

#[derive(Debug)]
pub(crate) enum Banco {
    Ausente,
    Perdido,
    PorNascer,
    Ilegivel(rusqlite::Error),
    Nascido,
}

impl Banco {
    pub(crate) fn em(pasta: &Path, espera: Duration) -> Result<Self, Erro> {
        match Self::procurar(pasta, espera) {
            Err(Erro::Banco(causa)) if esta_danificado(&causa) => Ok(Self::Ilegivel(causa)),
            Err(Erro::Banco(causa)) if esta_ocupado(&causa) => Err(Erro::BibliotecaEmUso),
            resposta => resposta,
        }
    }

    fn procurar(pasta: &Path, espera: Duration) -> Result<Self, Erro> {
        let banco = caminho_do_banco(pasta);
        if !banco.is_file() {
            let do_rookery =
                caminho_do_uso(pasta).exists() || caminho_das_miniaturas(pasta).exists();
            let usada = do_rookery && tem_sinal_de_uso(pasta)?;
            if !banco.is_file() {
                return Ok(if usada { Self::Perdido } else { Self::Ausente });
            }
        }
        if !falta_o_formato(&banco, espera)? {
            return Ok(Self::Nascido);
        }
        let usada = tem_tabelas(&banco, espera)? || tem_sinal_de_uso(pasta)?;
        Ok(match (falta_o_formato(&banco, espera)?, usada) {
            (false, _) => Self::Nascido,
            (true, true) => Self::Perdido,
            (true, false) => Self::PorNascer,
        })
    }
}

pub(crate) fn exigir_banco(pasta: &Path) -> Result<(), Erro> {
    match Banco::em(pasta, ESPERA)? {
        Banco::Ausente => Err(Erro::BibliotecaNaoEncontrada {
            caminho: pasta.to_path_buf(),
        }),
        Banco::Perdido => Err(Erro::BancoPerdido {
            caminho: caminho_do_banco(pasta),
        }),
        Banco::Ilegivel(causa) => Err(causa.into()),
        Banco::PorNascer | Banco::Nascido => Ok(()),
    }
}

fn sem_bytes(banco: &Path) -> Result<bool, Erro> {
    let dados = fs::metadata(banco).map_err(Erro::arquivo(banco))?;
    Ok(dados.len() == 0)
}

fn falta_o_formato(banco: &Path, espera: Duration) -> Result<bool, Erro> {
    Ok(sem_bytes(banco)? || migration::sem_formato(&abrir_sem_tocar_no_diario(banco, espera)?)?)
}

fn tem_tabelas(banco: &Path, espera: Duration) -> Result<bool, Erro> {
    Ok(!sem_bytes(banco)? && !sem_tabelas(&abrir_sem_tocar_no_diario(banco, espera)?)?)
}

fn tem_sinal_de_uso(pasta: &Path) -> Result<bool, Erro> {
    let miniaturas = caminho_das_miniaturas(pasta);
    let miniaturas_sem_tabelas = !miniaturas.exists()
        || Connection::open(&miniaturas)
            .and_then(|conexao| sem_tabelas(&conexao))
            .unwrap_or(false);
    Ok(!miniaturas_sem_tabelas || !so_tem_arquivos(pasta)?)
}

fn sem_tabelas(conexao: &Connection) -> rusqlite::Result<bool> {
    conexao.query_row("SELECT count(*) = 0 FROM sqlite_schema", [], |linha| {
        linha.get(0)
    })
}

fn so_tem_arquivos(pasta: &Path) -> Result<bool, Erro> {
    for entrada in fs::read_dir(pasta).map_err(Erro::arquivo(pasta))? {
        let entrada = entrada.map_err(Erro::arquivo(pasta))?;
        let tipo = entrada.file_type().map_err(Erro::arquivo(pasta))?;
        if !tipo.is_file() && !entrada.file_name().to_string_lossy().starts_with('.') {
            return Ok(false);
        }
    }
    Ok(true)
}
