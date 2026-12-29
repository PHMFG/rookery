use std::fs;
use std::path::Path;

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Revision([u8; 32]);

impl Revision {
    pub(crate) fn of(bytes: &[u8]) -> Self {
        Self(blake3::hash(bytes).into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    pub bytes: Vec<u8>,
    pub revision: Revision,
}

pub fn read(path: impl AsRef<Path>) -> Result<Contents, Error> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(Error::file(path))?;
    Ok(Contents {
        revision: Revision::of(&bytes),
        bytes,
    })
}
