use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::PathBuf;

use rustix::fs::fsync;
use serde_json::Value;

use super::change::{Change, ChangeId};
use crate::{Error, Expected, read, write};

const SUPERSEDED_LIMIT: usize = 1_000;

pub(super) struct Log {
    path: PathBuf,
    changes: Vec<Change>,
    positions: HashMap<ChangeId, usize>,
    file: Option<u64>,
    read_up_to: u64,
    superseded: usize,
    has_newer_lines: bool,
    completed_by_newer: HashSet<ChangeId>,
}

impl Log {
    pub(super) fn new(path: PathBuf) -> Self {
        Self {
            path,
            changes: Vec::new(),
            positions: HashMap::new(),
            file: None,
            read_up_to: 0,
            superseded: 0,
            has_newer_lines: false,
            completed_by_newer: HashSet::new(),
        }
    }

    pub(super) fn changes(&self) -> &[Change] {
        &self.changes
    }

    pub(super) fn find(&self, id: ChangeId) -> Result<&Change, Error> {
        self.positions
            .get(&id)
            .and_then(|position| self.changes.get(*position))
            .ok_or(Error::ChangeNotFound)
    }

    pub(super) const fn has_newer_lines(&self) -> bool {
        self.has_newer_lines
    }

    pub(super) fn is_completed_by_newer(&self, id: ChangeId) -> bool {
        self.completed_by_newer.contains(&id)
    }

    pub(super) fn refresh(&mut self) -> Result<(), Error> {
        let mut file = match File::open(&self.path) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => {
                *self = Self::new(self.path.clone());
                return Ok(());
            }
            opened => opened.map_err(Error::file(&self.path))?,
        };
        let metadata = file.metadata().map_err(Error::file(&self.path))?;
        if self.file != Some(metadata.ino()) || metadata.len() < self.read_up_to {
            *self = Self::new(self.path.clone());
            self.file = Some(metadata.ino());
        }
        let mut new = Vec::new();
        file.seek(SeekFrom::Start(self.read_up_to))
            .and_then(|_| file.read_to_end(&mut new))
            .map_err(Error::file(&self.path))?;
        let whole_lines = new
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1);
        for line in new[..whole_lines].split(|byte| *byte == b'\n') {
            self.take(line);
        }
        self.read_up_to += whole_lines as u64;
        Ok(())
    }

    fn take(&mut self, line: &[u8]) {
        if line.is_empty() {
            return;
        }
        let change = serde_json::from_slice::<Change>(line).ok();
        if let Some(newer) = what_only_a_newer_program_knows(line, change.as_ref()) {
            self.has_newer_lines = true;
            self.completed_by_newer.extend(id_in(&newer));
        }
        let Some(change) = change else {
            return;
        };
        let position = *self
            .positions
            .entry(change.id)
            .or_insert(self.changes.len());
        match self.changes.get_mut(position) {
            Some(old) => {
                *old = change;
                self.superseded += 1;
            }
            None => self.changes.push(change),
        }
    }

    pub(super) fn append(&mut self, change: &Change) -> Result<(), Error> {
        let mut line = Vec::from(b"\n");
        serde_json::to_writer(&mut line, change)
            .map_err(|cause| Error::file(&self.path)(std::io::Error::from(cause)))?;
        line.push(b'\n');
        OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.path)
            .and_then(|mut file| {
                file.write_all(&line)?;
                Ok(fsync(&file)?)
            })
            .map_err(Error::file(&self.path))?;
        self.refresh()?;
        if self.superseded > SUPERSEDED_LIMIT.max(self.changes.len()) && !self.has_newer_lines {
            self.compact()?;
        }
        Ok(())
    }

    fn compact(&mut self) -> Result<(), Error> {
        let mut lines = Vec::new();
        for change in &self.changes {
            serde_json::to_writer(&mut lines, change)
                .map_err(|cause| Error::file(&self.path)(std::io::Error::from(cause)))?;
            lines.push(b'\n');
        }
        let current = read(&self.path)?.revision;
        write(&self.path, &lines, Expected::Revision(current))?;
        self.refresh()
    }
}

fn what_only_a_newer_program_knows(line: &[u8], change: Option<&Change>) -> Option<Value> {
    let known = change.and_then(|change| serde_json::to_vec(change).ok());
    if known.as_deref() == Some(line) {
        return None;
    }
    let said = without_nulls(serde_json::from_slice(line).ok()?);
    let known = known.and_then(|known| serde_json::from_slice(&known).ok());
    (known.map(without_nulls).as_ref() != Some(&said)).then_some(said)
}

fn without_nulls(mut value: Value) -> Value {
    if let Value::Object(fields) = &mut value {
        fields.retain(|_, value| !value.is_null());
    }
    value
}

fn id_in(line: &Value) -> Option<ChangeId> {
    line.get("id")?.as_str()?.to_owned().try_into().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::change::{Change, ChangeId, ChangeKind};
    use super::{Log, SUPERSEDED_LIMIT};
    use crate::Revision;

    fn change(at: i64) -> Change {
        Change {
            id: ChangeId::new(),
            at,
            author: None,
            path: "page.md".into(),
            kind: ChangeKind::Deleted {
                before: Revision::of(b"one"),
            },
        }
    }

    fn amend_past_the_limit(log: &mut Log) {
        let mut typing = change(0);
        for at in 0..=SUPERSEDED_LIMIT + 10 {
            typing.at = i64::try_from(at).unwrap();
            log.append(&typing).unwrap();
        }
    }

    #[test]
    fn what_a_newer_program_wrote_stays_when_the_log_is_tidied() {
        let known = serde_json::to_string(&change(1)).unwrap();
        for newer in [
            known.replacen('{', r#"{"pinned":true,"#, 1),
            known.replace("deleted", "pinned"),
        ] {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("changes.jsonl");
            fs::write(&path, format!("{newer}\n")).unwrap();
            amend_past_the_limit(&mut Log::new(path.clone()));
            assert!(fs::read_to_string(&path).unwrap().contains(&newer));
        }
    }

    #[test]
    fn a_line_cut_in_the_middle_does_not_stop_the_tidying() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("changes.jsonl");
        fs::write(&path, r#"{"id":"cut in the"#).unwrap();
        amend_past_the_limit(&mut Log::new(path.clone()));
        assert!(fs::metadata(&path).unwrap().len() < 10_000);
    }

    #[test]
    fn a_change_amended_many_times_does_not_make_the_log_grow_forever() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("changes.jsonl");
        let mut log = Log::new(path.clone());
        let mut other_program = Log::new(path.clone());
        let first = change(0);
        let mut typing = change(1);
        log.append(&first).unwrap();
        other_program.refresh().unwrap();
        for at in 1..=SUPERSEDED_LIMIT + 10 {
            typing.at = i64::try_from(at).unwrap();
            log.append(&typing).unwrap();
        }
        other_program.refresh().unwrap();
        assert_eq!(log.changes(), [first, typing]);
        assert_eq!(other_program.changes(), log.changes());
        assert!(fs::metadata(&path).unwrap().len() < 10_000);
    }
}
