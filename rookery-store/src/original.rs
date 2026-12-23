use std::ffi::OsStr;
use std::fs::{self, File, Permissions};
use std::io;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::{Erro, Impressao, ItemId, espaco};

const SO_LEITURA: u32 = 0o444;
const TRAVAS_DO_FINDER: u32 = 0x0006_0006;

pub(crate) struct Copia {
    pub impressao: Impressao,
    pub bytes: u64,
    pub extensao: String,
    pub caminho: PathBuf,
}

pub(crate) fn pasta_dos_originais(pasta: &Path) -> PathBuf {
    pasta.join("originais")
}

pub(crate) fn ha_algum(pasta: &Path) -> bool {
    !arquivos(&pasta_dos_originais(pasta)).is_empty()
}

pub(crate) fn arquivos(pasta: &Path) -> Vec<PathBuf> {
    let Ok(entradas) = fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut lista: Vec<PathBuf> = entradas
        .filter_map(Result::ok)
        .filter(|entrada| entrada.file_name() != ".DS_Store")
        .flat_map(|entrada| match entrada.file_type() {
            Ok(tipo) if tipo.is_dir() => arquivos(&entrada.path()),
            Ok(tipo) if tipo.is_file() => vec![entrada.path()],
            _ => Vec::new(),
        })
        .collect();
    lista.sort();
    lista
}

pub(crate) fn mesmo_arquivo(um: &Path, outro: &Path) -> bool {
    match (fs::metadata(um), fs::metadata(outro)) {
        (Ok(um), Ok(outro)) => (um.dev(), um.ino()) == (outro.dev(), outro.ino()),
        _ => false,
    }
}

pub(crate) fn inteiro(caminho: &Path, impressao: Impressao, bytes: u64) -> bool {
    fs::metadata(caminho).is_ok_and(|dados| dados.len() == bytes)
        && calcular(caminho).is_ok_and(|(presente, _)| presente == impressao)
}

pub(crate) fn separar_alterado(pasta: &Path, alterado: &Path) -> Result<(), Erro> {
    let Some(nome) = alterado.file_name() else {
        return Ok(());
    };
    let separados = pasta.join("copias").join("alterados");
    fs::create_dir_all(&separados).map_err(Erro::arquivo(&separados))?;
    let destino = separados.join(format!("{}-{}", ItemId::novo(), nome.to_string_lossy()));
    match fs::rename(alterado, &destino) {
        Err(causa) if causa.kind() != io::ErrorKind::NotFound => {
            Err(Erro::arquivo(alterado)(causa))
        }
        _ => Ok(()),
    }
}

pub(crate) fn pasta_de_entrada(pasta: &Path) -> PathBuf {
    pasta_dos_originais(pasta).join(".entrando")
}

pub(crate) fn caminho(pasta: &Path, impressao: Impressao, extensao: &str) -> PathBuf {
    let nome = impressao.to_string();
    let destino = pasta_dos_originais(pasta).join(&nome[..2]).join(&nome);
    if extensao.is_empty() {
        destino
    } else {
        destino.with_extension(extensao)
    }
}

pub(crate) fn copiar(pasta: &Path, origem: &Path) -> Result<Copia, Erro> {
    let entrada = pasta_de_entrada(pasta);
    fs::create_dir_all(&entrada).map_err(Erro::arquivo(&entrada))?;
    espaco::exigir_para_copia(pasta, origem)?;
    let provisorio = entrada.join(ItemId::novo().to_string());
    let resultado = receber(pasta, origem, &provisorio);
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

pub(crate) fn calcular(caminho: &Path) -> Result<(Impressao, u64), Erro> {
    let arquivo = File::open(caminho).map_err(Erro::arquivo(caminho))?;
    let mut calculo = blake3::Hasher::new();
    calculo
        .update_reader(arquivo)
        .map_err(Erro::arquivo(caminho))?;
    Ok((Impressao::nova(calculo.finalize().into()), calculo.count()))
}

pub(crate) fn extensao(origem: &Path) -> String {
    origem
        .extension()
        .and_then(OsStr::to_str)
        .filter(|texto| {
            texto.len() <= 12 && texto.chars().all(|letra| letra.is_ascii_alphanumeric())
        })
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

pub(crate) fn duplicar(origem: &Path, destino: &Path) -> Result<u64, Erro> {
    let copiado = if protegido(origem) {
        copiar_so_o_conteudo(origem, destino)
    } else {
        fs::copy(origem, destino)
    };
    let bytes = copiado.map_err(|causa| espaco::traduzir(causa, origem, 0))?;
    fs::set_permissions(destino, Permissions::from_mode(SO_LEITURA))
        .map_err(Erro::arquivo(destino))?;
    let arquivo = File::open(destino).map_err(Erro::arquivo(destino))?;
    rustix::fs::fsync(&arquivo).map_err(|causa| espaco::traduzir(causa.into(), destino, bytes))?;
    Ok(bytes)
}

fn protegido(origem: &Path) -> bool {
    fs::metadata(origem).is_ok_and(|dados| dados.st_flags() & TRAVAS_DO_FINDER != 0)
}

fn copiar_so_o_conteudo(origem: &Path, destino: &Path) -> io::Result<u64> {
    io::copy(&mut File::open(origem)?, &mut File::create_new(destino)?)
}

pub(crate) fn colocar(provisorio: &Path, destino: &Path) -> Result<(), Erro> {
    if let Some(subpasta) = destino.parent() {
        fs::create_dir_all(subpasta).map_err(Erro::arquivo(subpasta))?;
    }
    fs::rename(provisorio, destino).map_err(Erro::arquivo(destino))
}

fn receber(pasta: &Path, origem: &Path, provisorio: &Path) -> Result<Copia, Erro> {
    duplicar(origem, provisorio)?;
    let (impressao, bytes) = calcular(provisorio)?;
    let presentes = achar(pasta, impressao);
    let bom = presentes
        .iter()
        .find(|presente| inteiro(presente, impressao, bytes));
    let caminho = if let Some(bom) = bom {
        bom.clone()
    } else {
        let destino = if let Some(alterado) = presentes.first() {
            separar_alterado(pasta, alterado)?;
            alterado.clone()
        } else {
            caminho(pasta, impressao, &extensao(origem))
        };
        colocar(provisorio, &destino)?;
        destino
    };
    Ok(Copia {
        impressao,
        bytes,
        extensao: extensao(&caminho),
        caminho,
    })
}

fn achar(pasta: &Path, impressao: Impressao) -> Vec<PathBuf> {
    let sem_extensao = caminho(pasta, impressao, "");
    let (Some(subpasta), Some(nome)) = (sem_extensao.parent(), sem_extensao.file_name()) else {
        return Vec::new();
    };
    let Ok(entradas) = fs::read_dir(subpasta) else {
        return Vec::new();
    };
    let mut presentes: Vec<PathBuf> = entradas
        .filter_map(Result::ok)
        .filter(|entrada| entrada.file_type().is_ok_and(|tipo| tipo.is_file()))
        .map(|entrada| entrada.path())
        .filter(|presente| presente.file_stem() == Some(nome))
        .collect();
    presentes.sort();
    presentes
}
