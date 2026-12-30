use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use rustix::fs::fsync;

use crate::{Error, Revision, read};

pub(super) struct Versions {
    folder: PathBuf,
}

impl Versions {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub(super) fn keep(&self, bytes: &[u8]) -> Result<Revision, Error> {
        let revision = Revision::of(bytes);
        let place = self.place(revision);
        if self.read(revision).is_err() {
            let aside = place.with_extension("part");
            File::options()
                .create(true)
                .write(true)
                .truncate(true)
                .mode(0o600)
                .open(&aside)
                .and_then(|mut file| {
                    file.write_all(bytes)?;
                    fsync(&file)?;
                    fs::rename(&aside, &place)
                })
                .map_err(Error::file(&place))?;
        }
        Ok(revision)
    }

    pub(super) fn read(&self, revision: Revision) -> Result<Vec<u8>, Error> {
        let contents = read(self.place(revision))?;
        match contents.revision == revision {
            true => Ok(contents.bytes),
            false => Err(Error::DamagedVersion),
        }
    }

    pub(super) fn delete(&self, revision: Revision) -> Result<(), Error> {
        let place = self.place(revision);
        match fs::remove_file(&place) {
            Err(cause) if cause.kind() != ErrorKind::NotFound => Err(Error::file(place)(cause)),
            _ => Ok(()),
        }
    }

    fn place(&self, revision: Revision) -> PathBuf {
        self.folder.join(revision.to_string())
    }
}
