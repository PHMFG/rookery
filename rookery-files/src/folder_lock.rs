use std::collections::BTreeSet;
use std::fs::{File, TryLockError};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::Error;

const LONGEST_WAIT: Duration = Duration::from_secs(10);
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(2);

type FolderIdentity = (u64, u64);

static TAKEN_IN_THIS_PROGRAM: Mutex<BTreeSet<FolderIdentity>> = Mutex::new(BTreeSet::new());

pub(crate) enum FolderLock {
    OnTheDisk(File),
    InThisProgram(FolderIdentity),
}

fn taken_in_this_program() -> MutexGuard<'static, BTreeSet<FolderIdentity>> {
    TAKEN_IN_THIS_PROGRAM
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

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
        let metadata = handle.metadata().map_err(Error::file(folder))?;
        let identity = (metadata.dev(), metadata.ino());
        let started = Instant::now();
        loop {
            match attempt(&handle) {
                Ok(()) => return Ok(Self::OnTheDisk(handle)),
                Err(TryLockError::Error(_)) if taken_in_this_program().insert(identity) => {
                    return Ok(Self::InThisProgram(identity));
                }
                Err(_) if started.elapsed() >= limit => {
                    return Err(Error::FolderInUse {
                        path: folder.to_owned(),
                    });
                }
                Err(_) => sleep(BETWEEN_ATTEMPTS),
            }
        }
    }
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        match self {
            Self::OnTheDisk(handle) => {
                let _closing_also_unlocks = handle.unlock();
            }
            Self::InThisProgram(identity) => {
                taken_in_this_program().remove(identity);
            }
        }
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
    fn on_a_disk_without_locks_the_same_program_still_takes_turns() {
        let (folder, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let no_locks = |_: &File| Err(TryLockError::Error(ErrorKind::Unsupported.into()));
        let limit = Duration::from_millis(20);
        let first = FolderLock::wait_up_to(folder.path(), limit, no_locks);
        assert!(first.is_ok());
        assert!(FolderLock::wait_up_to(other.path(), limit, no_locks).is_ok());
        assert!(matches!(
            FolderLock::wait_up_to(folder.path(), limit, no_locks),
            Err(Error::FolderInUse { .. })
        ));
        drop(first);
        assert!(FolderLock::wait_up_to(folder.path(), limit, no_locks).is_ok());
    }
}
