use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};

use crate::Error;

pub(super) struct Folder {
    root: PathBuf,
    storage: PathBuf,
}

impl Folder {
    pub(super) fn open(root: &Path, storage: &Path) -> Result<Self, Error> {
        let root = fs::canonicalize(root).map_err(Error::file(root))?;
        create_private_folder(storage)?;
        let storage = fs::canonicalize(storage).map_err(Error::file(storage))?;
        match root.starts_with(&storage) {
            true => Err(Error::OutsideFolder { path: root }),
            false => Ok(Self { root, storage }),
        }
    }

    pub(super) fn storage(&self) -> &Path {
        &self.storage
    }

    pub(super) fn whole(&self, inside: &Path) -> PathBuf {
        self.root.join(inside)
    }

    pub(super) fn existing(&self, path: &Path) -> Result<PathBuf, Error> {
        let whole = self.root.join(self.new_name(path)?);
        let is_link = fs::symlink_metadata(&whole).is_ok_and(|metadata| metadata.is_symlink());
        match fs::canonicalize(&whole) {
            Ok(real) if !is_link => self.inside(&real, path),
            _ => self.inside(&whole, path),
        }
    }

    pub(super) fn pointed_to(&self, path: &Path) -> Result<PathBuf, Error> {
        let whole = self.root.join(self.new_name(path)?);
        match fs::canonicalize(&whole) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => self.inside(&whole, path),
            real => self.inside(&real.map_err(Error::file(path))?, path),
        }
    }

    pub(super) fn new_name(&self, path: &Path) -> Result<PathBuf, Error> {
        let outside = || Error::OutsideFolder {
            path: path.to_owned(),
        };
        let whole = self.root.join(path);
        let name = whole.file_name().ok_or_else(outside)?;
        let folder = whole.parent().ok_or_else(outside)?;
        self.inside(&real_folder(folder).ok_or_else(outside)?.join(name), path)
    }

    fn inside(&self, whole: &Path, asked: &Path) -> Result<PathBuf, Error> {
        let touches_the_storage =
            whole.starts_with(&self.storage) || self.storage.starts_with(whole);
        whole
            .strip_prefix(&self.root)
            .ok()
            .filter(|inside| inside.to_str().is_some_and(|text| !text.is_empty()))
            .filter(|_| !touches_the_storage)
            .map(Path::to_owned)
            .ok_or_else(|| Error::OutsideFolder {
                path: asked.to_owned(),
            })
    }
}

pub(super) fn create_private_folder(place: &Path) -> Result<(), Error> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(place)
        .map_err(Error::file(place))
}

fn real_folder(folder: &Path) -> Option<PathBuf> {
    if let Ok(real) = fs::canonicalize(folder) {
        return Some(real);
    }
    match folder.components().next_back()? {
        Component::Normal(name) if fs::symlink_metadata(folder).is_err() => {
            Some(real_folder(folder.parent()?)?.join(name))
        }
        _ => None,
    }
}
