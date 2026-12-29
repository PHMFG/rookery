use std::env;
use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::connection::{UseLock, open_for_watching};
use crate::session::SharedConnection;
use crate::{Error, LibraryId};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
const OWNER_ONLY: u32 = 0o700;

#[derive(Clone, Debug)]
pub struct Stopper {
    path: PathBuf,
    is_stopped: Arc<AtomicBool>,
}

impl Stopper {
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
        let _it_also_looks_every_second =
            UnixDatagram::unbound().and_then(|socket| socket.send_to(&[1], &self.path));
    }

    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Relaxed)
    }
}

pub struct Watcher {
    connection: SharedConnection,
    seen: i64,
    bell: UnixDatagram,
    stopper: Stopper,
    _use_lock: UseLock,
}

impl Watcher {
    pub(crate) fn open(
        folder: &Path,
        library: LibraryId,
        use_lock: UseLock,
    ) -> Result<Self, Error> {
        let socket_folder = socket_folder(library);
        DirBuilder::new()
            .recursive(true)
            .mode(OWNER_ONLY)
            .create(&socket_folder)
            .map_err(Error::file(&socket_folder))?;
        let path = socket_folder.join(short_name(LibraryId::new()));
        let bell = UnixDatagram::bind(&path).map_err(Error::file(&path))?;
        let connection = SharedConnection::enter(folder, open_for_watching)?;
        let seen = data_version(&connection)?;
        Ok(Self {
            connection,
            seen,
            bell,
            stopper: Stopper {
                path,
                is_stopped: Arc::default(),
            },
            _use_lock: use_lock,
        })
    }

    pub fn stopper(&self) -> Stopper {
        self.stopper.clone()
    }

    pub fn wait(&mut self, limit: Duration) -> Result<bool, Error> {
        let end = Instant::now().checked_add(limit);
        loop {
            self.connection.require_unmoved()?;
            if self.stopper.is_stopped() {
                return Ok(false);
            }
            let current = data_version(&self.connection)?;
            if current != self.seen {
                self.seen = current;
                return Ok(true);
            }
            let missing = end.map_or(POLL_INTERVAL, |end| {
                end.saturating_duration_since(Instant::now())
            });
            if missing.is_zero() {
                return Ok(false);
            }
            self.listen(missing.min(POLL_INTERVAL))?;
        }
    }

    fn listen(&self, time: Duration) -> Result<(), Error> {
        self.bell
            .set_read_timeout(Some(time))
            .map_err(Error::file(&self.stopper.path))?;
        match self.bell.recv(&mut [0; 1]) {
            Ok(_) => Ok(()),
            Err(cause)
                if matches!(
                    cause.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                Ok(())
            }
            Err(cause) => Err(Error::file(&self.stopper.path)(cause)),
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.stopper.path);
    }
}

pub(crate) fn ring(library: LibraryId) {
    let (Ok(neighbors), Ok(socket)) = (
        fs::read_dir(socket_folder(library)),
        UnixDatagram::unbound(),
    ) else {
        return;
    };
    let _ = socket.set_nonblocking(true);
    for neighbor in neighbors.filter_map(Result::ok) {
        let path = neighbor.path();
        if let Err(cause) = socket.send_to(&[1], &path)
            && cause.kind() == ErrorKind::ConnectionRefused
        {
            let _ = fs::remove_file(&path);
        }
    }
}

fn socket_folder(library: LibraryId) -> PathBuf {
    env::temp_dir().join(format!("rookery-{}", short_name(library)))
}

fn short_name(id: LibraryId) -> String {
    let [.., a, b, c, d] = id.bytes();
    format!("{a:02x}{b:02x}{c:02x}{d:02x}")
}

fn data_version(connection: &Connection) -> Result<i64, Error> {
    let version = connection.query_row("PRAGMA main.data_version", [], |row| row.get(0))?;
    Ok(version)
}
