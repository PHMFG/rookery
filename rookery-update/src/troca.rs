use std::fs::{self, File};
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, RenameFlags, fsync, renameat_with};
use rustix::io::Errno;

use crate::estado::Estado;
use crate::oficina::Oficina;
use crate::{Erro, reabertura};

#[derive(Debug)]
pub struct Pronta {
    pub(crate) app: PathBuf,
    pub(crate) novo: PathBuf,
    pub(crate) estado: Estado,
    pub(crate) oficina: Oficina,
}

#[derive(Debug)]
pub struct Trocada {
    app: PathBuf,
    estado: Estado,
    _oficina: Oficina,
}

impl Pronta {
    pub fn trocar(self) -> Result<Trocada, Erro> {
        trocar_de_lugar(&self.novo, &self.app)?;
        if let Some(pasta) = self.app.parent() {
            firmar(pasta).ok();
        }
        Ok(Trocada {
            app: self.app,
            estado: self.estado,
            _oficina: self.oficina,
        })
    }
}

impl Trocada {
    pub fn reabrir(self, texto: &str) -> Result<(), Erro> {
        self.estado
            .guardar_texto(texto)
            .and_then(|()| reabertura::agendar(&self.app))
            .map_err(|causa| Erro::NaoReabriu(Box::new(causa)))
    }
}

fn trocar_de_lugar(novo: &Path, app: &Path) -> Result<(), Erro> {
    match renameat_with(CWD, novo, CWD, app, RenameFlags::EXCHANGE) {
        Ok(()) => Ok(()),
        Err(Errno::NOTSUP | Errno::INVAL | Errno::XDEV) => Err(Erro::DiscoSemTroca),
        Err(Errno::NOENT) => Err(Erro::AppMudouDeLugar),
        Err(causa) => Err(Erro::Arquivo {
            caminho: app.to_owned(),
            causa: causa.into(),
        }),
    }
}

pub(crate) fn gravar(app: &Path) -> Result<(), Erro> {
    enviar_ao_disco(app)?;
    firmar(app)
}

fn enviar_ao_disco(caminho: &Path) -> Result<(), Erro> {
    let tipo = fs::symlink_metadata(caminho)
        .map_err(Erro::arquivo(caminho))?
        .file_type();
    if tipo.is_symlink() {
        return Ok(());
    }
    if tipo.is_dir() {
        for entrada in fs::read_dir(caminho).map_err(Erro::arquivo(caminho))? {
            enviar_ao_disco(&entrada.map_err(Erro::arquivo(caminho))?.path())?;
        }
    }
    let aberto = File::open(caminho).map_err(Erro::arquivo(caminho))?;
    fsync(aberto).map_err(|causa| Erro::arquivo(caminho)(causa.into()))
}

fn firmar(pasta: &Path) -> Result<(), Erro> {
    File::open(pasta)
        .and_then(|aberta| aberta.sync_all())
        .map_err(Erro::arquivo(pasta))
}
