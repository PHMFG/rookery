use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::{Failure, hex};

const READ_SIZE: usize = 1024 * 1024;

pub(super) struct ModelFile {
    name: &'static str,
    bytes: u64,
    checksum: &'static str,
}

pub(super) const WEIGHTS: ModelFile = ModelFile {
    name: "model.safetensors",
    bytes: 1_488_915_288,
    checksum: "197a32965d4b1105faf060417baa899e193fb73cd401f42ec9295234d5553d79",
};

pub(super) const VOCABULARY: ModelFile = ModelFile {
    name: "tokenizer.json",
    bytes: 32170510,
    checksum: "4d777ef5bdc1aa36227abdfb77c3e49e7b9c892d16e1b6bda41c393504828be4",
};

impl ModelFile {
    pub fn find(&self, folder: &Path) -> Result<PathBuf, Failure> {
        let path = folder.join(self.name);
        match fs::metadata(&path) {
            Ok(data) if data.len() == self.bytes => Ok(path),
            Ok(data) => Err(Failure::Model(format!(
                "{} has {} bytes, and it should have {}",
                self.name,
                data.len(),
                self.bytes
            ))),
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => Err(Failure::ModelMissing),
            Err(cause) => Err(Failure::Model(format!("{}: {cause}", self.name))),
        }
    }

    fn verify(&self, folder: &Path) -> Result<(), Failure> {
        let checksum = checksum_of(&self.find(folder)?)
            .map_err(|cause| Failure::Model(format!("{}: {cause}", self.name)))?;
        if checksum == self.checksum {
            Ok(())
        } else {
            Err(Failure::Model(format!(
                "the checksum of {} does not match",
                self.name
            )))
        }
    }
}

pub fn verify_model(folder: &Path) -> Result<(), Failure> {
    VOCABULARY.verify(folder)?;
    WEIGHTS.verify(folder)
}

fn checksum_of(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut checksum = Sha256::new();
    let mut part = vec![0; READ_SIZE];
    loop {
        match file.read(&mut part)? {
            0 => return Ok(hex::encode(&checksum.finalize())),
            read => checksum.update(&part[..read]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: ModelFile = ModelFile {
        name: "hello.txt",
        bytes: 3,
        checksum: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    };

    #[test]
    fn the_right_file_passes_and_a_replaced_one_is_rejected() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(HELLO.verify(folder.path()), Err(Failure::ModelMissing));
        fs::write(folder.path().join(HELLO.name), "abc").unwrap();
        assert_eq!(HELLO.verify(folder.path()), Ok(()));
        fs::write(folder.path().join(HELLO.name), "abd").unwrap();
        assert!(matches!(
            HELLO.verify(folder.path()),
            Err(Failure::Model(_))
        ));
        fs::write(folder.path().join(HELLO.name), "ab").unwrap();
        assert!(matches!(HELLO.find(folder.path()), Err(Failure::Model(_))));
    }
}
