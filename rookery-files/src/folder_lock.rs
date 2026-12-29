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
        Self::wait_up_to(folder, LONGEST_WAIT)
    }

    fn wait_up_to(folder: &Path, limit: Duration) -> Result<Self, Error> {
        let handle = File::open(folder).map_err(Error::file(folder))?;
        let started = Instant::now();
        loop {
            match handle.try_lock() {
                Ok(()) => return Ok(Self(handle)),
                Err(TryLockError::Error(cause)) => return Err(Error::file(folder)(cause)),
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
    use std::time::Duration;

    use super::FolderLock;
    use crate::Error;

    #[test]
    fn whoever_waits_too_long_gets_an_answer() {
        let folder = tempfile::tempdir().unwrap();
        let first = FolderLock::wait(folder.path()).unwrap();
        let limit = Duration::from_millis(20);
        assert!(matches!(
            FolderLock::wait_up_to(folder.path(), limit),
            Err(Error::FolderInUse { .. })
        ));
        drop(first);
        assert!(FolderLock::wait_up_to(folder.path(), limit).is_ok());
    }
}
