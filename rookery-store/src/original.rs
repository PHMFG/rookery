use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::{Erro, Impressao, ItemId};

const BLOCO: usize = 256 * 1024;

pub(crate) struct Copia {
    pub impressao: Impressao,
    pub bytes: u64,
    pub extensao: String,
}

pub(crate) fn caminho(pasta: &Path, impressao: Impressao, extensao: &str) -> PathBuf {
    let nome = impressao.to_string();
    let destino = pasta.join("originais").join(&nome[..2]).join(&nome);
    if extensao.is_empty() {
        destino
    } else {
        destino.with_extension(extensao)
    }
}

pub(crate) fn copiar(pasta: &Path, origem: &Path) -> Result<Copia, Erro> {
    let entrada = pasta.join("originais").join(".entrando");
    fs::create_dir_all(&entrada).map_err(Erro::arquivo(&entrada))?;
    let provisorio = entrada.join(ItemId::novo().to_string());
    let copia = transferir(origem, &provisorio);
    let resultado = copia.and_then(|(impressao, bytes)| {
        let extensao = extensao(origem);
        let destino = caminho(pasta, impressao, &extensao);
        if !destino.exists() {
            colocar(&provisorio, &destino)?;
        }
        Ok(Copia {
            impressao,
            bytes,
            extensao,
        })
    });
    match fs::remove_file(&provisorio) {
        Err(causa) if causa.kind() != io::ErrorKind::NotFound && resultado.is_ok() => {
            Err(Erro::Arquivo {
                caminho: provisorio,
                causa,
            })
        }
        _ => resultado,
    }
}

fn transferir(origem: &Path, destino: &Path) -> Result<(Impressao, u64), Erro> {
    let mut leitura = File::open(origem).map_err(Erro::arquivo(origem))?;
    let mut escrita = File::create_new(destino).map_err(Erro::arquivo(destino))?;
    let mut calculo = blake3::Hasher::new();
    let mut bloco = vec![0; BLOCO];
    let mut total = 0;
    loop {
        let lidos = leitura.read(&mut bloco).map_err(Erro::arquivo(origem))?;
        if lidos == 0 {
            break;
        }
        calculo.update(&bloco[..lidos]);
        escrita
            .write_all(&bloco[..lidos])
            .map_err(Erro::arquivo(destino))?;
        total += lidos as u64;
    }
    escrita.sync_data().map_err(Erro::arquivo(destino))?;
    Ok((Impressao::nova(calculo.finalize().into()), total))
}

fn colocar(provisorio: &Path, destino: &Path) -> Result<(), Erro> {
    if let Some(subpasta) = destino.parent() {
        fs::create_dir_all(subpasta).map_err(Erro::arquivo(subpasta))?;
    }
    fs::rename(provisorio, destino).map_err(Erro::arquivo(destino))
}

fn extensao(origem: &Path) -> String {
    origem
        .extension()
        .and_then(OsStr::to_str)
        .filter(|texto| {
            texto.len() <= 12 && texto.chars().all(|letra| letra.is_ascii_alphanumeric())
        })
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}
