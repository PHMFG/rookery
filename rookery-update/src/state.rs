use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

use crate::Error;

const INTERVAL: Duration = Duration::from_secs(23 * 60 * 60);

#[derive(Clone, Debug)]
pub(crate) struct State {
    folder: PathBuf,
}

#[derive(Debug)]
pub(crate) struct LockGuard(File);

impl Drop for LockGuard {
    fn drop(&mut self) {
        self.0.unlock().ok();
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Record {
    #[serde(rename = "procurado_em")]
    checked_at: Option<u64>,
    #[serde(rename = "adiado_no_dia")]
    postponed_on: Option<String>,
}

impl State {
    pub const fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn is_due(&self, now: SystemTime) -> bool {
        self.record()
            .checked_at
            .and_then(|seconds| seconds_since_1970(now).checked_sub(seconds))
            .is_none_or(|elapsed| elapsed >= INTERVAL.as_secs())
    }

    pub fn is_postponed(&self, now: SystemTime) -> bool {
        let today = local_date(now, &TimeZone::system());
        today.is_some() && self.record().postponed_on == today
    }

    pub fn record_check(&self, now: SystemTime) -> Result<(), Error> {
        self.write_record(&Record {
            checked_at: Some(seconds_since_1970(now)),
            ..self.record()
        })
    }

    pub fn postpone(&self, now: SystemTime) -> Result<(), Error> {
        self.write_record(&Record {
            postponed_on: local_date(now, &TimeZone::system()),
            ..self.record()
        })
    }

    pub fn save_message(&self, text: &str) -> Result<(), Error> {
        self.write(&self.message_path(), text.as_bytes())
    }

    pub fn take_message(&self) -> Result<Option<String>, Error> {
        let path = self.message_path();
        let data = match fs::read(&path) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(None),
            data => data.map_err(Error::file(&path))?,
        };
        fs::remove_file(&path).map_err(Error::file(&path))?;
        Ok(String::from_utf8(data).ok().filter(|text| !text.is_empty()))
    }

    pub fn try_lock(&self) -> Result<Option<LockGuard>, Error> {
        self.create_folder()?;
        let path = self.folder.join("atualizacao.lock");
        let lock = File::create(&path).map_err(Error::file(&path))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(LockGuard(lock))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(cause)) => Err(Error::File { path, cause }),
        }
    }

    fn record(&self) -> Record {
        fs::read(self.record_path())
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    fn write_record(&self, record: &Record) -> Result<(), Error> {
        let path = self.record_path();
        let data = serde_json::to_vec(record).map_err(|cause| Error::file(&path)(cause.into()))?;
        self.write(&path, &data)
    }

    fn write(&self, path: &Path, data: &[u8]) -> Result<(), Error> {
        self.create_folder()?;
        let temp_path = path.with_extension("novo");
        fs::write(&temp_path, data).map_err(Error::file(&temp_path))?;
        fs::rename(&temp_path, path).map_err(Error::file(path))
    }

    fn create_folder(&self) -> Result<(), Error> {
        fs::create_dir_all(&self.folder).map_err(Error::file(&self.folder))
    }

    fn record_path(&self) -> PathBuf {
        self.folder.join("atualizacao.json")
    }

    fn message_path(&self) -> PathBuf {
        self.folder.join("reabrir.txt")
    }
}

fn seconds_since_1970(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn local_date(now: SystemTime, time_zone: &TimeZone) -> Option<String> {
    let timestamp = Timestamp::try_from(now).ok()?;
    Some(timestamp.to_zoned(time_zone.clone()).date().to_string())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use jiff::civil::date;
    use jiff::tz::{TimeZone, offset};

    use super::{State, local_date};

    #[test]
    fn the_lock_is_released_even_if_a_child_program_still_holds_a_copy() {
        let folder = tempfile::tempdir().unwrap();
        let state = State::new(folder.path().to_owned());
        let lock = state.try_lock().unwrap().unwrap();
        let child_copy = lock.0.try_clone().unwrap();
        assert!(state.try_lock().unwrap().is_none());
        drop(lock);
        assert!(state.try_lock().unwrap().is_some());
        drop(child_copy);
    }

    #[test]
    fn the_day_changes_at_the_users_midnight() {
        let three_hours_behind = TimeZone::fixed(offset(-3));
        let end_of_day: SystemTime = date(2026, 12, 22)
            .at(23, 59, 59, 0)
            .to_zoned(three_hours_behind.clone())
            .unwrap()
            .timestamp()
            .into();
        let one_second_later = end_of_day + Duration::from_secs(1);
        assert_eq!(
            local_date(end_of_day, &three_hours_behind).as_deref(),
            Some("2026-12-22")
        );
        assert_eq!(
            local_date(one_second_later, &three_hours_behind).as_deref(),
            Some("2026-12-23")
        );
    }
}
