use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use super::change::{Change, ChangeId, what_only_a_newer_program_knows};
use crate::Error;
use crate::move_file::move_without_replacing;

const ENTRY: &str = "entry.json";
const CONTENT: &str = "content";

pub(super) struct Trash {
    folder: PathBuf,
}

impl Trash {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    pub(super) fn has_newer_entries(&self) -> bool {
        let is_newer = |place: PathBuf| {
            let entry = fs::read(place.join(ENTRY)).unwrap_or_default();
            let known = serde_json::from_slice::<Change>(&entry).ok();
            what_only_a_newer_program_knows(&entry, known.as_ref()).is_some()
        };
        fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .any(|place| is_newer(place.path()))
    }

    pub(super) fn put(&self, file: &Path, change: &Change) -> Result<(), Error> {
        let place = self.folder.join(change.id.to_string());
        let content = place.join(CONTENT);
        let entry = serde_json::to_vec(change)
            .map_err(|cause| Error::file(&place)(io::Error::from(cause)))?;
        fs::create_dir_all(&content)
            .and_then(|()| fs::write(place.join(ENTRY), entry))
            .map_err(Error::file(&place))?;
        move_without_replacing(file, &content.join(name(file))).map_err(|cause| {
            let _an_entry_without_a_file_is_not_shown = fs::remove_dir_all(&place);
            Error::file(file)(cause)
        })
    }

    pub(super) fn take(&self, change: &Change, to: &Path) -> Result<(), Error> {
        let place = self.folder.join(change.id.to_string());
        let file = self.file(change);
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder).map_err(Error::file(folder))?;
        }
        move_without_replacing(&file, to).map_err(|cause| match cause.kind() {
            ErrorKind::AlreadyExists => Error::Changed {
                path: to.to_owned(),
            },
            _ => Error::file(&file)(cause),
        })?;
        let _an_entry_without_a_file_is_not_shown = fs::remove_dir(place.join(CONTENT))
            .and_then(|()| fs::remove_file(place.join(ENTRY)))
            .and_then(|()| fs::remove_dir(place));
        Ok(())
    }

    pub(super) fn delete(&self, change: &Change) -> Result<(), Error> {
        let place = self.folder.join(change.id.to_string());
        fs::remove_dir_all(&place).map_err(Error::file(place))
    }

    pub(super) fn find(&self, id: ChangeId) -> Result<Change, Error> {
        self.entry(&self.folder.join(id.to_string()))
            .ok_or(Error::ChangeNotFound)
    }

    pub(super) fn list(&self) -> Result<Vec<Change>, Error> {
        let mut entries: Vec<_> = fs::read_dir(&self.folder)
            .map_err(Error::file(&self.folder))?
            .filter_map(|place| self.entry(&place.ok()?.path()))
            .collect();
        entries.sort_by_key(|change| std::cmp::Reverse(change.at));
        Ok(entries)
    }

    pub(super) fn files(&self, change: &Change) -> Vec<PathBuf> {
        let mut files = Vec::new();
        list_files(&self.file(change), &change.path, &mut files);
        files
    }

    fn entry(&self, place: &Path) -> Option<Change> {
        let change = serde_json::from_slice(&fs::read(place.join(ENTRY)).ok()?).ok()?;
        fs::symlink_metadata(self.file(&change))
            .is_ok()
            .then_some(change)
    }

    fn file(&self, change: &Change) -> PathBuf {
        let content = self.folder.join(change.id.to_string()).join(CONTENT);
        content.join(name(&change.path))
    }
}

fn name(path: &Path) -> &OsStr {
    path.file_name().unwrap_or_default()
}

fn list_files(place: &Path, path: &Path, files: &mut Vec<PathBuf>) {
    let is_folder = fs::symlink_metadata(place).is_ok_and(|metadata| metadata.is_dir());
    if !is_folder {
        files.push(path.to_owned());
        return;
    }
    for entry in fs::read_dir(place).into_iter().flatten().flatten() {
        list_files(&entry.path(), &path.join(entry.file_name()), files);
    }
}
