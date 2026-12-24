use std::fs::{self, File};
use std::io::{BufReader, Read, Seek};
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;
use zip::read::ExtractOptions;
use zip::result::ZipError;

use crate::Erro;

const MAIOR_APP: u64 = 4 * 1024 * 1024 * 1024;
const MAIS_ARQUIVOS: usize = 100_000;

pub(crate) fn extrair(pacote: &Path, destino: &Path) -> Result<PathBuf, Erro> {
    let arquivo = File::open(pacote).map_err(Erro::arquivo(pacote))?;
    let mut zip = ZipArchive::new(BufReader::new(arquivo)).map_err(traduzir)?;
    let app = destino.join(nome_do_app(&zip)?);
    let ajustes = ExtractOptions::default()
        .with_size_limit(MAIOR_APP)
        .enforce_header_consistency(true);
    zip.extract_with_options(destino, ajustes)
        .map_err(traduzir)?;
    recusar_atalho_para_fora(&app, &app.canonicalize().map_err(Erro::arquivo(&app))?)?;
    Ok(app)
}

fn recusar_atalho_para_fora(pasta: &Path, app: &Path) -> Result<(), Erro> {
    for entrada in fs::read_dir(pasta).map_err(Erro::arquivo(pasta))? {
        let entrada = entrada.map_err(Erro::arquivo(pasta))?;
        let caminho = entrada.path();
        let tipo = entrada.file_type().map_err(Erro::arquivo(&caminho))?;
        if tipo.is_dir() {
            recusar_atalho_para_fora(&caminho, app)?;
        } else if tipo.is_symlink() && !fica_dentro(&caminho, app) {
            return Err(invalido("atalho que sai do app"));
        }
    }
    Ok(())
}

fn fica_dentro(atalho: &Path, app: &Path) -> bool {
    atalho
        .canonicalize()
        .is_ok_and(|alvo| alvo.starts_with(app))
}

fn nome_do_app<R: Read + Seek>(zip: &ZipArchive<R>) -> Result<String, Erro> {
    if zip.len() > MAIS_ARQUIVOS {
        return Err(invalido("arquivos demais"));
    }
    if zip.has_duplicate_names() {
        return Err(invalido("dois arquivos com o mesmo nome"));
    }
    let mut app = None;
    for nome in zip.file_names() {
        let nome = nome.map_err(traduzir)?;
        let raiz = raiz(&nome)?;
        match &app {
            None => app = Some(raiz),
            Some(primeira) if *primeira == raiz => {}
            Some(_) => return Err(invalido("mais de uma pasta na raiz")),
        }
    }
    app.filter(|nome| nome.ends_with(".app"))
        .ok_or_else(|| invalido("nenhum .app na raiz"))
}

fn raiz(nome: &str) -> Result<String, Erro> {
    let mut partes = Path::new(nome).components();
    let primeira = match partes.next() {
        Some(Component::Normal(parte)) => parte.to_string_lossy().into_owned(),
        _ => return Err(invalido("caminho que sai da pasta")),
    };
    if partes.all(|parte| matches!(parte, Component::Normal(_))) {
        Ok(primeira)
    } else {
        Err(invalido("caminho que sai da pasta"))
    }
}

fn traduzir(causa: ZipError) -> Erro {
    match causa {
        ZipError::Io(causa) if causa.raw_os_error().is_some() => Erro::Arquivo {
            caminho: PathBuf::from("a pasta da versão nova"),
            causa,
        },
        _ => invalido(&causa.to_string()),
    }
}

fn invalido(causa: &str) -> Erro {
    Erro::PacoteInvalido(causa.to_owned())
}
