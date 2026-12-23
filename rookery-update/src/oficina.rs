use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::Erro;
use crate::estado::{Estado, Trava};

#[derive(Debug)]
pub(crate) struct Oficina {
    pasta: PathBuf,
    _trava: Trava,
}

impl Oficina {
    pub fn montar(app: &Path, estado: &Estado) -> Result<Self, Erro> {
        recusar_pasta_provisoria(app)?;
        if !app.join("Contents").is_dir() {
            return Err(Erro::AppMudouDeLugar);
        }
        let trava = estado.travar()?.ok_or(Erro::EmAndamento)?;
        let oficina = Self {
            pasta: ao_lado(app),
            _trava: trava,
        };
        apagar(&oficina.pasta)?;
        let extraido = oficina.extraido();
        fs::create_dir_all(&extraido).map_err(Erro::arquivo(&extraido))?;
        Ok(oficina)
    }

    pub fn pacote(&self) -> PathBuf {
        self.pasta.join("pacote.zip")
    }

    pub fn extraido(&self) -> PathBuf {
        self.pasta.join("app")
    }

    pub fn desmontar(self) -> Result<(), Erro> {
        apagar(&self.pasta)
    }
}

pub(crate) fn limpar(app: &Path, estado: &Estado) -> Result<(), Erro> {
    match estado.travar()? {
        Some(_trava) => apagar(&ao_lado(app)),
        None => Ok(()),
    }
}

pub(crate) fn apagar(pasta: &Path) -> Result<(), Erro> {
    match fs::remove_dir_all(pasta) {
        Err(causa) if causa.kind() != ErrorKind::NotFound => Err(Erro::Arquivo {
            caminho: pasta.to_owned(),
            causa,
        }),
        _ => Ok(()),
    }
}

fn ao_lado(app: &Path) -> PathBuf {
    let mut nome = OsString::from(".");
    nome.push(app.file_stem().unwrap_or(OsStr::new("app")));
    nome.push(".atualizacao");
    app.with_file_name(nome)
}

fn recusar_pasta_provisoria(app: &Path) -> Result<(), Erro> {
    if app
        .components()
        .any(|parte| parte.as_os_str() == "AppTranslocation")
    {
        Err(Erro::PastaProvisoria)
    } else {
        Ok(())
    }
}
