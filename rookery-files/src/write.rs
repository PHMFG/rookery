use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use crate::folder_lock::FolderLock;
use crate::replace::Draft;
use crate::{Error, Revision};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    Absent,
    Revision(Revision),
}

pub fn write(path: impl AsRef<Path>, bytes: &[u8], expected: Expected) -> Result<Revision, Error> {
    let place = Place::find(path.as_ref())?;
    let _turn = FolderLock::wait(&place.folder)?;
    let new = Revision::of(bytes);
    match expected {
        Expected::Absent => Draft::beside(&place.folder, &place.path).create(bytes)?,
        Expected::Revision(old) if old != writable_revision(&place.path)? => {
            return Err(Error::Changed { path: place.path });
        }
        Expected::Revision(old) if old == new => {}
        Expected::Revision(old) => {
            Draft::beside(&place.folder, &place.path).replace(bytes, old)?;
        }
    }
    Ok(new)
}

struct Place {
    folder: PathBuf,
    path: PathBuf,
}

impl Place {
    fn find(path: &Path) -> Result<Self, Error> {
        let path = match fs::canonicalize(path) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => new_path(path)?,
            found => found.map_err(Error::file(path))?,
        };
        let folder = path.parent().unwrap_or(&path).to_owned();
        Ok(Self { folder, path })
    }
}

fn new_path(path: &Path) -> Result<PathBuf, Error> {
    let no_name = || Error::file(path)(ErrorKind::InvalidFilename);
    let name = path.file_name().ok_or_else(no_name)?;
    let folder = match path.parent() {
        Some(folder) if folder.as_os_str() != OsStr::new("") => folder,
        _ => Path::new("."),
    };
    let folder = fs::canonicalize(folder).map_err(Error::file(folder))?;
    Ok(folder.join(name))
}

fn writable_revision(path: &Path) -> Result<Revision, Error> {
    let mut bytes = Vec::new();
    match OpenOptions::new().read(true).write(true).open(path) {
        Err(cause) if cause.kind() == ErrorKind::NotFound => Err(Error::Changed {
            path: path.to_owned(),
        }),
        opened => opened
            .and_then(|mut file| file.read_to_end(&mut bytes))
            .map(|_| Revision::of(&bytes))
            .map_err(Error::file(path)),
    }
}
