use std::fs::{File, TryLockError};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::Error;

const LONGEST_WAIT: Duration = Duration::from_secs(10);
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(2);

pub(crate) struct FolderLock(File);

impl FolderLock {
    pub(crate) fn wait(folder: &Path) -> Result<Self, Error> {
        Self::wait_up_to(folder, LONGEST_WAIT, File::try_lock)
    }

    fn wait_up_to(
        folder: &Path,
        limit: Duration,
        attempt: impl Fn(&File) -> Result<(), TryLockError>,
    ) -> Result<Self, Error> {
        let handle = File::open(folder).map_err(Error::file(folder))?;
        let started = Instant::now();
        loop {
            match attempt(&handle) {
                Ok(()) | Err(TryLockError::Error(_)) => return Ok(Self(handle)),
                Err(TryLockError::WouldBlock) if started.elapsed() >= limit => {
                    return Err(Error::FolderInUse {
                        path: folder.to_owned(),
                    });
                }
                Err(TryLockError::WouldBlock) => sleep(BETWEEN_ATTEMPTS),
            }
        }
    }
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        let _closing_also_unlocks = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{File, TryLockError};
    use std::io::ErrorKind;
    use std::time::Duration;

    use super::FolderLock;
    use crate::Error;

    #[test]
    fn whoever_waits_too_long_gets_an_answer() {
        let folder = tempfile::tempdir().unwrap();
        let first = FolderLock::wait(folder.path()).unwrap();
        let limit = Duration::from_millis(20);
        assert!(matches!(
            FolderLock::wait_up_to(folder.path(), limit, File::try_lock),
            Err(Error::FolderInUse { .. })
        ));
        drop(first);
        assert!(FolderLock::wait_up_to(folder.path(), limit, File::try_lock).is_ok());
    }

    #[test]
    fn a_disk_without_locks_still_accepts_writes() {
        let folder = tempfile::tempdir().unwrap();
        let no_locks = |_: &File| Err(TryLockError::Error(ErrorKind::Unsupported.into()));
        let limit = Duration::from_millis(20);
        assert!(FolderLock::wait_up_to(folder.path(), limit, no_locks).is_ok());
    }
}
