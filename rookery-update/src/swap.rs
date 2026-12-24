use std::fs::{self, File};
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, RenameFlags, fsync, renameat_with};
use rustix::io::Errno;

use crate::state::State;
use crate::workshop::Workshop;
use crate::{Error, reopen};

#[derive(Debug)]
pub struct Ready {
    pub(crate) app: PathBuf,
    pub(crate) new_app: PathBuf,
    pub(crate) state: State,
    pub(crate) workshop: Workshop,
}

#[derive(Debug)]
pub struct Swapped {
    app: PathBuf,
    state: State,
    _workshop: Workshop,
}

impl Ready {
    pub fn swap(self) -> Result<Swapped, Error> {
        exchange(&self.new_app, &self.app)?;
        if let Some(folder) = self.app.parent() {
            sync_dir(folder).ok();
        }
        Ok(Swapped {
            app: self.app,
            state: self.state,
            _workshop: self.workshop,
        })
    }
}

impl Swapped {
    pub fn reopen(self, text: &str) -> Result<(), Error> {
        self.state
            .save_message(text)
            .and_then(|()| reopen::schedule(&self.app))
            .map_err(|cause| Error::DidNotReopen(Box::new(cause)))
    }
}

fn exchange(new_app: &Path, app: &Path) -> Result<(), Error> {
    match renameat_with(CWD, new_app, CWD, app, RenameFlags::EXCHANGE) {
        Ok(()) => Ok(()),
        Err(Errno::NOTSUP | Errno::INVAL | Errno::XDEV) => Err(Error::DiskWithoutSwap),
        Err(Errno::NOENT) => Err(Error::AppMoved),
        Err(cause) => Err(Error::File {
            path: app.to_owned(),
            cause: cause.into(),
        }),
    }
}

pub(crate) fn persist(app: &Path) -> Result<(), Error> {
    sync_to_disk(app)?;
    sync_dir(app)
}

fn sync_to_disk(path: &Path) -> Result<(), Error> {
    let file_type = fs::symlink_metadata(path)
        .map_err(Error::file(path))?
        .file_type();
    if file_type.is_symlink() {
        return Ok(());
    }
    if file_type.is_dir() {
        for entry in fs::read_dir(path).map_err(Error::file(path))? {
            sync_to_disk(&entry.map_err(Error::file(path))?.path())?;
        }
    }
    let file = File::open(path).map_err(Error::file(path))?;
    fsync(file).map_err(|cause| Error::file(path)(cause.into()))
}

fn sync_dir(folder: &Path) -> Result<(), Error> {
    File::open(folder)
        .and_then(|dir| dir.sync_all())
        .map_err(Error::file(folder))
}
