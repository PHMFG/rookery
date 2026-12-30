use std::fs;
use std::path::PathBuf;

use super::change::{Change, ChangeId, ChangeKind};
use super::{History, Reason, past};
use crate::{Error, Expected, Revision, write};

impl History {
    pub fn last_to_undo(&mut self, author: &str) -> Result<Option<Change>, Error> {
        self.log.refresh()?;
        let is_theirs = |change: &&Change| {
            change.author.as_deref() == Some(author)
                && change.undoes.is_none()
                && !self.is_undone(change.id)
        };
        Ok(self.log.changes().iter().rev().find(is_theirs).cloned())
    }

    pub fn undo(&mut self, change: ChangeId, author: &str) -> Result<Change, Error> {
        let _turn = self.take_turn()?;
        let change = self.log.find(change)?.clone();
        self.notice_now(&change.path)?;
        let current = past::last_content(self.log.changes(), &change.path);
        if self.is_undone(change.id) || current != change.kind.content_after() {
            return Err(self.changed(&change.path));
        }
        let path = change.path.clone();
        let reason = Reason {
            undoes: Some(change.id),
            ..Reason::asked_by(author)
        };
        match change.kind {
            ChangeKind::Created { .. } | ChangeKind::Restored { .. } => {
                self.trash_because(path, reason)
            }
            ChangeKind::Written { before, after } => {
                let bytes = self.versions.read(before)?;
                self.write_because(path, &bytes, Expected::Revision(after), reason)?
                    .ok_or(Error::ChangeNotFound)
            }
            ChangeKind::Renamed { from, .. } => self.rename_because(path, from, reason),
            ChangeKind::MovedToTrash { .. } => self.restore_because(change.id, reason),
            ChangeKind::Deleted { before } => self.write_again(path, before, change.id, reason),
        }
    }

    fn write_again(
        &mut self,
        path: PathBuf,
        content: Revision,
        deleted: ChangeId,
        reason: Reason,
    ) -> Result<Change, Error> {
        let whole = self.folder.whole(&path);
        if let Some(folder) = whole.parent() {
            fs::create_dir_all(folder).map_err(Error::file(folder))?;
        }
        write(whole, &self.versions.read(content)?, Expected::Absent)?;
        let kind = ChangeKind::Restored {
            from: deleted,
            content: Some(content),
        };
        self.record(reason.change(path, kind))
    }

    fn is_undone(&self, id: ChangeId) -> bool {
        self.log
            .changes()
            .iter()
            .any(|change| change.undoes == Some(id) && !self.is_undone(change.id))
    }
}
