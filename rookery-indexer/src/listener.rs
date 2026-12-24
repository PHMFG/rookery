use std::fs::{self, File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use crate::{Error, address};

const LOCK_FILE: &str = "indexador.trava";
const OWNER_ONLY: u32 = 0o600;

pub(crate) struct Listener {
    pub socket: UnixListener,
    pub address: PathBuf,
    _lock: File,
}

impl Listener {
    pub fn open(library: &Path) -> Result<Option<Self>, Error> {
        let path = library.join(LOCK_FILE);
        let lock = File::options()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(Error::file(&path))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(cause)) => return Err(Error::file(&path)(cause)),
        }
        let (socket, address) = listen(library).map_err(Error::file(library))?;
        Ok(Some(Self {
            socket,
            address,
            _lock: lock,
        }))
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        remove_socket(&self.address);
    }
}

fn listen(library: &Path) -> io::Result<(UnixListener, PathBuf)> {
    let mut failure = io::ErrorKind::InvalidFilename.into();
    for address in address::candidates(library)? {
        match listen_on(&address) {
            Ok(socket) => return Ok((socket, address)),
            Err(cause) => failure = cause,
        }
    }
    Err(failure)
}

fn listen_on(address: &Path) -> io::Result<UnixListener> {
    remove_socket(address);
    let socket = UnixListener::bind(address)?;
    fs::set_permissions(address, Permissions::from_mode(OWNER_ONLY))?;
    Ok(socket)
}

fn remove_socket(address: &Path) {
    if fs::symlink_metadata(address).is_ok_and(|data| data.file_type().is_socket()) {
        let _already_gone = fs::remove_file(address);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_program_per_library() {
        let folder = tempfile::tempdir().unwrap();
        let first = Listener::open(folder.path()).unwrap();
        assert!(first.is_some());
        assert!(Listener::open(folder.path()).unwrap().is_none());
        drop(first);
        assert!(Listener::open(folder.path()).unwrap().is_some());
    }

    #[test]
    fn a_socket_left_over_from_a_crash_is_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let leftover = folder.path().join("indexador.sock");
        drop(UnixListener::bind(&leftover).unwrap());
        assert!(leftover.exists());
        let listener = Listener::open(folder.path()).unwrap().unwrap();
        assert!(
            listener
                .address
                .starts_with(folder.path().canonicalize().unwrap())
        );
    }

    #[test]
    fn a_file_with_the_socket_name_is_never_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let document = folder.path().join("indexador.sock");
        fs::write(&document, "importante").unwrap();
        let listener = Listener::open(folder.path()).unwrap().unwrap();
        assert!(listener.address.starts_with(std::env::temp_dir()));
        assert_eq!(fs::read_to_string(&document).unwrap(), "importante");
    }
}
