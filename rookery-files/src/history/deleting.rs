use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::change::{Change, ChangeId, ChangeKind, milliseconds_since_1970};
use super::{History, Reason, past};
use crate::{Error, Revision};

impl History {
    pub fn move_to_trash(&mut self, path: impl AsRef<Path>, author: &str) -> Result<Change, Error> {
        let path = self.folder.existing(path.as_ref())?;
        let _turn = self.take_turn()?;
        self.trash_because(path, Reason::asked_by(author))
    }

    pub fn trash(&self) -> Result<Vec<Change>, Error> {
        self.trash.list()
    }

    pub fn restore(&mut self, trashed: ChangeId, author: &str) -> Result<Change, Error> {
        let _turn = self.take_turn()?;
        self.restore_because(trashed, Reason::asked_by(author))
    }

    pub fn empty_trash(&mut self, older_than: Duration) -> Result<Vec<Change>, Error> {
        let _turn = self.take_turn()?;
        if self.log.has_newer_lines() || self.trash.has_newer_entries() {
            return Err(Error::UsedByNewerVersion);
        }
        let limit = SystemTime::now()
            .checked_sub(older_than)
            .map_or(0, milliseconds_since_1970);
        let mut deleted = self.trash.list()?;
        deleted.retain(|change| change.at <= limit);
        for change in &deleted {
            self.record_if_missing(change)?;
            let (revisions, owners) = self.only_in_the_past_of(change);
            self.forget(revisions, &owners)?;
            self.trash.delete(change)?;
        }
        Ok(deleted)
    }

    fn record_if_missing(&mut self, change: &Change) -> Result<(), Error> {
        match self.log.mentions(change.id) {
            true => Ok(()),
            false => self.log.append(change),
        }
    }

    pub(super) fn trash_because(&mut self, path: PathBuf, reason: Reason) -> Result<Change, Error> {
        self.notice_now(&path)?;
        let content = past::last_content(self.log.changes(), &path);
        let whole = self.folder.whole(&path);
        let change = reason.change(path, ChangeKind::MovedToTrash { content });
        self.trash.put(&whole, &change)?;
        self.record(change)
    }

    pub(super) fn restore_because(
        &mut self,
        trashed: ChangeId,
        reason: Reason,
    ) -> Result<Change, Error> {
        let entry = self.trash.find(trashed)?;
        let path = self.folder.new_name(&entry.path)?;
        self.notice_now(&path)?;
        self.trash.take(&entry, &self.folder.whole(&path))?;
        self.record_if_missing(&entry)?;
        let kind = ChangeKind::Restored {
            from: trashed,
            content: entry.kind.revisions().next(),
        };
        self.record(reason.change(path, kind))
    }

    pub(super) fn is_no_longer_there(&self, last: &Change) -> bool {
        match last.kind {
            ChangeKind::Deleted { .. } => true,
            ChangeKind::MovedToTrash { .. } => self.trash.find(last.id).is_err(),
            _ => false,
        }
    }

    pub(super) fn trashed_without_a_record(&self, path: &Path) -> Result<Option<Change>, Error> {
        let trashed = self.trash.list()?;
        Ok(trashed
            .into_iter()
            .find(|change| change.path == path && !self.log.mentions(change.id)))
    }

    fn only_in_the_past_of(&self, trashed: &Change) -> (HashSet<Revision>, HashSet<ChangeId>) {
        let changes = self.log.changes();
        let end = changes.iter().position(|change| change.id == trashed.id);
        let until_the_trash = &changes[..end.map_or(changes.len(), |at| at + 1)];
        let past: Vec<_> = self
            .trash
            .files(trashed)
            .iter()
            .flat_map(|path| past::of(until_the_trash, path))
            .collect();
        (
            past.iter()
                .flat_map(|change| change.kind.revisions())
                .collect(),
            past.iter().map(|change| change.id).collect(),
        )
    }
}
