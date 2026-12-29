use std::fs::File;
use std::io::{self, Write as _};
use std::path::Path;

use crate::{Error, Fingerprint, disk_space, original};

#[derive(Clone, Copy)]
pub(crate) enum Source<'a> {
    File(&'a Path),
    Bytes { name: &'a str, content: &'a [u8] },
}

impl Source<'_> {
    pub fn name(self) -> String {
        match self {
            Self::File(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            Self::Bytes { name, .. } => name.to_owned(),
        }
    }

    pub fn extension(self) -> String {
        match self {
            Self::File(path) => original::extension(path),
            Self::Bytes { name, .. } => original::extension(name.as_ref()),
        }
    }

    pub fn fingerprint(self) -> Result<(Fingerprint, u64), Error> {
        match self {
            Self::File(path) => original::compute(path),
            Self::Bytes { content, .. } => Ok((
                Fingerprint::new(blake3::hash(content).into()),
                content.len() as u64,
            )),
        }
    }

    pub fn require_space(self, folder: &Path) -> Result<(), Error> {
        match self {
            Self::File(path) => disk_space::require_space_to_copy(folder, path),
            Self::Bytes { content, .. } => disk_space::require(folder, content.len() as u64),
        }
    }

    pub fn write_to(self, destination: &Path) -> Result<(), Error> {
        match self {
            Self::File(path) => original::duplicate(path, destination).map(drop),
            Self::Bytes { content, .. } => {
                let bytes = content.len() as u64;
                write_new(destination, content)
                    .map_err(|cause| disk_space::translate(cause, destination, bytes))?;
                original::seal(destination, bytes)
            }
        }
    }
}

fn write_new(destination: &Path, content: &[u8]) -> io::Result<()> {
    File::create_new(destination)?.write_all(content)
}
