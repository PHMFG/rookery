use std::fs;
use std::path::Path;

use rusqlite::Connection;

use crate::conexao::{
    abrir_sem_tocar_no_diario, caminho_das_miniaturas, caminho_do_banco, caminho_do_uso,
    esta_danificado,
};
use crate::{Erro, migracao};

#[derive(Debug)]
pub(crate) enum Banco {
    Ausente,
    Perdido,
    PorNascer,
    Ilegivel(rusqlite::Error),
    Nascido,
}

impl Banco {
    pub(crate) fn em(pasta: &Path) -> Result<Self, Erro> {
        match Self::procurar(pasta) {
            Err(Erro::Banco(causa)) if esta_danificado(&causa) => Ok(Self::Ilegivel(causa)),
            resposta => resposta,
        }
    }

    fn procurar(pasta: &Path) -> Result<Self, Erro> {
        let banco = caminho_do_banco(pasta);
        if !banco.is_file() {
            let do_rookery =
                caminho_do_uso(pasta).exists() || caminho_das_miniaturas(pasta).exists();
            let usada = do_rookery && tem_sinal_de_uso(pasta)?;
            if !banco.is_file() {
                return Ok(if usada { Self::Perdido } else { Self::Ausente });
            }
        }
        if !falta_o_formato(&banco)? {
            return Ok(Self::Nascido);
        }
        let usada = tem_tabelas(&banco)? || tem_sinal_de_uso(pasta)?;
        Ok(match (falta_o_formato(&banco)?, usada) {
            (false, _) => Self::Nascido,
            (true, true) => Self::Perdido,
            (true, false) => Self::PorNascer,
        })
    }
}

pub(crate) fn exigir_banco(pasta: &Path) -> Result<(), Erro> {
    match Banco::em(pasta)? {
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

fn falta_o_formato(banco: &Path) -> Result<bool, Erro> {
    Ok(sem_bytes(banco)? || migracao::sem_formato(&abrir_sem_tocar_no_diario(banco)?)?)
}

fn tem_tabelas(banco: &Path) -> Result<bool, Erro> {
    Ok(!sem_bytes(banco)? && !sem_tabelas(&abrir_sem_tocar_no_diario(banco)?)?)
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
