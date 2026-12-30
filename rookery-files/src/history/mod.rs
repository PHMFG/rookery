mod change;
mod deleting;
mod folder;
mod log;
mod past;
mod trash;
mod undo;
mod versions;

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use change::milliseconds_since_1970;
pub use change::{Change, ChangeId, ChangeKind};
use folder::{Folder, create_private_folder};
use log::Log;
use trash::Trash;
use versions::Versions;

use crate::folder_lock::FolderLock;
use crate::move_file::move_without_replacing;
use crate::{Error, Expected, Revision, read, write};

pub struct History {
    folder: Folder,
    turn: PathBuf,
    log: Log,
    versions: Versions,
    trash: Trash,
}

struct Reason {
    author: Option<String>,
    undoes: Option<ChangeId>,
}

impl Reason {
    fn asked_by(author: &str) -> Self {
        Self {
            author: Some(author.to_owned()),
            undoes: None,
        }
    }

    fn change(self, path: PathBuf, kind: ChangeKind) -> Change {
        Change {
            id: ChangeId::new(),
            at: milliseconds_since_1970(SystemTime::now()),
            author: self.author,
            path,
            kind,
            undoes: self.undoes,
        }
    }
}

impl History {
    pub fn open(folder: impl AsRef<Path>, storage: impl AsRef<Path>) -> Result<Self, Error> {
        let folder = Folder::open(folder.as_ref(), storage.as_ref())?;
        let versions = folder.storage().join("versions");
        let trash = folder.storage().join("trash");
        for place in [&versions, &trash] {
            create_private_folder(place)?;
        }
        Ok(Self {
            log: Log::new(folder.storage().join("changes.jsonl")),
            turn: versions.clone(),
            versions: Versions::new(versions),
            trash: Trash::new(trash),
            folder,
        })
    }

    pub fn write(
        &mut self,
        path: impl AsRef<Path>,
        bytes: &[u8],
        expected: Expected,
        author: &str,
    ) -> Result<Option<Change>, Error> {
        let path = self.folder.pointed_to(path.as_ref())?;
        let _turn = self.take_turn()?;
        self.write_because(path, bytes, expected, Reason::asked_by(author))
    }

    pub fn amend(&mut self, change: ChangeId, bytes: &[u8]) -> Result<Change, Error> {
        let _turn = self.take_turn()?;
        let mut change = self.log.find(change)?.clone();
        self.notice_now(&change.path)?;
        let is_the_last = past::of(self.log.changes(), &change.path)
            .first()
            .is_some_and(|last| last.id == change.id);
        let (ChangeKind::Created { after } | ChangeKind::Written { after, .. }) = &mut change.kind
        else {
            return Err(self.changed(&change.path));
        };
        if !is_the_last || self.log.is_completed_by_newer(change.id) {
            return Err(self.changed(&change.path));
        }
        let new = self.versions.keep(bytes)?;
        let old = std::mem::replace(after, new);
        self.write_or_forget(&change.path, bytes, Expected::Revision(old), new)?;
        change.at = milliseconds_since_1970(SystemTime::now());
        self.log.append(&change)?;
        self.forget([old].into(), &HashSet::new())?;
        Ok(change)
    }

    pub fn notice(&mut self, path: impl AsRef<Path>) -> Result<Option<Change>, Error> {
        let path = self.folder.pointed_to(path.as_ref())?;
        let _turn = self.take_turn()?;
        self.notice_now(&path)
    }

    pub fn rename(
        &mut self,
        from: impl AsRef<Path>,
        to: impl AsRef<Path>,
        author: &str,
    ) -> Result<Change, Error> {
        let from = self.folder.existing(from.as_ref())?;
        let to = self.folder.new_name(to.as_ref())?;
        let _turn = self.take_turn()?;
        self.rename_because(from, to, Reason::asked_by(author))
    }

    pub fn changes(&mut self) -> Result<Vec<Change>, Error> {
        self.log.refresh()?;
        Ok(self.log.changes().iter().rev().cloned().collect())
    }

    pub fn versions(&mut self, path: impl AsRef<Path>) -> Result<Vec<Change>, Error> {
        let path = self.folder.pointed_to(path.as_ref())?;
        self.log.refresh()?;
        let past = past::of(self.log.changes(), &path);
        Ok(past.into_iter().cloned().collect())
    }

    pub fn read_version(&self, revision: Revision) -> Result<Vec<u8>, Error> {
        self.versions.read(revision)
    }

    fn take_turn(&mut self) -> Result<FolderLock, Error> {
        create_private_folder(&self.turn)?;
        create_private_folder(self.trash.folder())?;
        let turn = FolderLock::wait(&self.turn)?;
        self.log.refresh()?;
        Ok(turn)
    }

    fn record(&mut self, change: Change) -> Result<Change, Error> {
        self.log.append(&change)?;
        Ok(change)
    }

    fn write_because(
        &mut self,
        path: PathBuf,
        bytes: &[u8],
        expected: Expected,
        reason: Reason,
    ) -> Result<Option<Change>, Error> {
        self.notice_now(&path)?;
        let before = past::last_content(self.log.changes(), &path);
        let after = self.versions.keep(bytes)?;
        self.write_or_forget(&path, bytes, expected, after)?;
        let kind = match before {
            Some(before) if before == after => return Ok(None),
            Some(before) => ChangeKind::Written { before, after },
            None => ChangeKind::Created { after },
        };
        self.record(reason.change(path, kind)).map(Some)
    }

    fn write_or_forget(
        &self,
        path: &Path,
        bytes: &[u8],
        expected: Expected,
        kept: Revision,
    ) -> Result<(), Error> {
        let written = write(self.folder.whole(path), bytes, expected);
        if written.is_err() {
            self.forget([kept].into(), &HashSet::new())?;
        }
        written.map(|_revision| ())
    }

    fn rename_because(
        &mut self,
        from: PathBuf,
        to: PathBuf,
        reason: Reason,
    ) -> Result<Change, Error> {
        self.notice_now(&from)?;
        let content = past::last_content(self.log.changes(), &from);
        let (old, new) = (self.folder.whole(&from), self.folder.whole(&to));
        fs::symlink_metadata(&old).map_err(Error::file(&old))?;
        match move_without_replacing(&old, &new) {
            Err(cause) if cause.kind() == ErrorKind::AlreadyExists && is_same(&old, &new) => {
                fs::rename(&old, &new).map_err(Error::file(&new))?;
            }
            Err(cause) if cause.kind() == ErrorKind::AlreadyExists => return Err(self.changed(&to)),
            moved => moved.map_err(Error::file(&new))?,
        }
        self.record(reason.change(to, ChangeKind::Renamed { from, content }))
    }

    fn notice_now(&mut self, path: &Path) -> Result<Option<Change>, Error> {
        let known = past::last_content(self.log.changes(), path);
        let current = self.current(path)?;
        let kind = match (known, current) {
            (known, current) if known == current => return Ok(None),
            (Some(before), Some(after)) => ChangeKind::Written { before, after },
            (None, Some(after)) => self.came_back(path, after),
            (Some(before), None) => ChangeKind::Deleted { before },
            (None, None) => return Ok(None),
        };
        if current.is_none()
            && let Some(trashed) = self.trashed_without_a_record(path)?
        {
            return self.record(trashed).map(Some);
        }
        let nobody_said = Reason {
            author: None,
            undoes: None,
        };
        self.record(nobody_said.change(path.to_owned(), kind))
            .map(Some)
    }

    fn came_back(&self, path: &Path, after: Revision) -> ChangeKind {
        match past::of(self.log.changes(), path).first() {
            Some(last) if self.is_no_longer_there(last) => ChangeKind::Restored {
                from: last.id,
                content: Some(after),
            },
            _ => ChangeKind::Created { after },
        }
    }

    fn current(&self, path: &Path) -> Result<Option<Revision>, Error> {
        let whole = self.folder.whole(path);
        if !fs::symlink_metadata(&whole).is_ok_and(|metadata| metadata.is_file()) {
            return Ok(None);
        }
        self.versions.keep(&read(&whole)?.bytes).map(Some)
    }

    fn forget(
        &self,
        mut revisions: HashSet<Revision>,
        owners: &HashSet<ChangeId>,
    ) -> Result<(), Error> {
        if self.log.has_newer_lines() {
            return Ok(());
        }
        for change in self.log.changes() {
            if !owners.contains(&change.id) {
                for revision in change.kind.revisions() {
                    revisions.remove(&revision);
                }
            }
        }
        revisions
            .into_iter()
            .try_for_each(|revision| self.versions.delete(revision))
    }

    fn changed(&self, path: &Path) -> Error {
        Error::Changed {
            path: self.folder.whole(path),
        }
    }
}

fn is_same(one: &Path, other: &Path) -> bool {
    let identity = |path| fs::symlink_metadata(path).map(|it| (it.dev(), it.ino()));
    matches!((identity(one), identity(other)), (Ok(one), Ok(other)) if one == other)
}
