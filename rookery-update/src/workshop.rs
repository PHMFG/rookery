use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::state::{LockGuard, State};

#[derive(Debug)]
pub(crate) struct Workshop {
    folder: PathBuf,
    _lock: LockGuard,
}

impl Workshop {
    pub fn set_up(app: &Path, state: &State) -> Result<Self, Error> {
        reject_temp_folder(app)?;
        if !app.join("Contents").is_dir() {
            return Err(Error::AppMoved);
        }
        let lock = state.try_lock()?.ok_or(Error::AlreadyRunning)?;
        let workshop = Self {
            folder: beside(app),
            _lock: lock,
        };
        remove_if_present(&workshop.folder)?;
        let extracted = workshop.extracted();
        fs::create_dir_all(&extracted).map_err(Error::file(&extracted))?;
        Ok(workshop)
    }

    pub fn archive(&self) -> PathBuf {
        self.folder.join("pacote.zip")
    }

    pub fn extracted(&self) -> PathBuf {
        self.folder.join("app")
    }

    pub fn tear_down(self) -> Result<(), Error> {
        remove_if_present(&self.folder)
    }
}

pub(crate) fn clean_up(app: &Path, state: &State) -> Result<(), Error> {
    match state.try_lock()? {
        Some(_lock) => remove_if_present(&beside(app)),
        None => Ok(()),
    }
}

pub(crate) fn remove_if_present(folder: &Path) -> Result<(), Error> {
    match fs::remove_dir_all(folder) {
        Err(cause) if cause.kind() != ErrorKind::NotFound => Err(Error::File {
            path: folder.to_owned(),
            cause,
        }),
        _ => Ok(()),
    }
}

fn beside(app: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(app.file_stem().unwrap_or(OsStr::new("app")));
    name.push(".atualizacao");
    app.with_file_name(name)
}

fn reject_temp_folder(app: &Path) -> Result<(), Error> {
    if app
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
    {
        Err(Error::TempFolder)
    } else {
        Ok(())
    }
}
