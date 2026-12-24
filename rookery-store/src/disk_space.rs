use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::Error;

const HEADROOM: u64 = 64 * 1024 * 1024;

pub(crate) fn require(folder: &Path, bytes: u64) -> Result<(), Error> {
    check(free(folder)?, bytes)
}

pub(crate) fn require_space_to_copy(folder: &Path, source: &Path) -> Result<(), Error> {
    let file = fs::metadata(source).map_err(Error::file(source))?;
    let destination = fs::metadata(folder).map_err(Error::file(folder))?;
    let same_disk = file.dev() == destination.dev();
    require(folder, if same_disk { 0 } else { file.len() })
}

pub(crate) fn translate(cause: io::Error, path: &Path, bytes: u64) -> Error {
    if cause.kind() == io::ErrorKind::StorageFull {
        Error::DiskFull { missing: bytes }
    } else {
        Error::File {
            path: path.to_path_buf(),
            cause,
        }
    }
}

fn free(folder: &Path) -> Result<u64, Error> {
    let disk =
        rustix::fs::statvfs(folder).map_err(|cause| Error::file(folder)(io::Error::from(cause)))?;
    Ok(disk.f_bavail.saturating_mul(disk.f_frsize))
}

fn check(free: u64, bytes: u64) -> Result<(), Error> {
    let needed = bytes.saturating_add(HEADROOM);
    if free >= needed {
        Ok(())
    } else {
        Err(Error::DiskFull {
            missing: needed - free,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_says_how_much_is_missing() {
        let error = check(HEADROOM, 10 * 1024 * 1024).unwrap_err();
        assert!(matches!(error, Error::DiskFull { missing } if missing == 10 * 1024 * 1024));
        assert!(error.to_string().contains("faltam 10 MB"));
    }

    #[test]
    fn a_file_that_fits_is_accepted() {
        let folder = tempfile::tempdir().unwrap();
        assert!(require(folder.path(), 1).is_ok());
        assert!(matches!(
            require(folder.path(), u64::MAX),
            Err(Error::DiskFull { .. })
        ));
    }
}
