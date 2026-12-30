use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher, recommended_watcher};

use crate::Error;
use crate::replace::DRAFT_EXTENSION;

const DATA_VOLUME: &str = "/System/Volumes/Data";
const FOLDER_CHECK: Duration = Duration::from_secs(1);
const QUIET: Duration = Duration::from_millis(20);
const LONGEST_GATHERING: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changes {
    Paths(Vec<PathBuf>),
    WholeFolder,
}

enum Heard {
    Event(notify::Result<Event>),
    Stop,
}

#[derive(Clone, Debug)]
pub struct Stopper {
    bell: Sender<Heard>,
    is_stopped: Arc<AtomicBool>,
}

impl Stopper {
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Relaxed);
        let _nobody_is_waiting = self.bell.send(Heard::Stop);
    }

    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Relaxed)
    }
}

pub struct FolderWatcher {
    folder: PathBuf,
    real_folder: PathBuf,
    identity: (u64, u64),
    heard: Receiver<Heard>,
    stopper: Stopper,
    _watcher: RecommendedWatcher,
}

impl FolderWatcher {
    pub fn open(folder: impl AsRef<Path>) -> Result<Self, Error> {
        let folder = folder.as_ref().to_owned();
        let real_folder = fs::canonicalize(&folder).map_err(Error::file(&folder))?;
        let identity = identity(&folder).map_err(Error::file(&folder))?;
        let real_folder = path_macos_uses(real_folder, identity);
        let (bell, heard) = channel();
        let stopper = Stopper {
            bell: bell.clone(),
            is_stopped: Arc::default(),
        };
        let not_watched = |cause| Error::file(&folder)(io::Error::other(cause));
        let mut watcher = recommended_watcher(move |event| {
            let _nobody_is_listening = bell.send(Heard::Event(event));
        })
        .map_err(not_watched)?;
        watcher
            .watch(&real_folder, RecursiveMode::Recursive)
            .map_err(not_watched)?;
        Ok(Self {
            folder,
            real_folder,
            identity,
            heard,
            stopper,
            _watcher: watcher,
        })
    }

    pub fn stopper(&self) -> Stopper {
        self.stopper.clone()
    }

    pub fn wait(&mut self, limit: Duration) -> Result<Option<Changes>, Error> {
        let end = Instant::now().checked_add(limit);
        loop {
            self.require_folder()?;
            if self.stopper.is_stopped() {
                return Ok(None);
            }
            let missing = end.map_or(FOLDER_CHECK, |end| {
                end.saturating_duration_since(Instant::now())
            });
            if let Ok(first) = self.heard.recv_timeout(missing.min(FOLDER_CHECK)) {
                let changes = self.gather(first);
                self.require_folder()?;
                if changes.is_some() {
                    return Ok(changes);
                }
            } else if missing <= FOLDER_CHECK && end.is_some() {
                return Ok(None);
            }
        }
    }

    fn gather(&self, first: Heard) -> Option<Changes> {
        let started = Instant::now();
        let mut paths = BTreeSet::new();
        let mut whole_folder = false;
        let mut next = Some(first);
        while let Some(heard) = next {
            match heard {
                Heard::Stop => break,
                Heard::Event(Ok(event)) if !event.need_rescan() => {
                    for path in &event.paths {
                        match path.strip_prefix(&self.real_folder) {
                            Ok(inside) if is_draft_or_empty(inside) => {}
                            Ok(inside) => {
                                paths.insert(self.folder.join(inside));
                            }
                            Err(_) => whole_folder = true,
                        }
                    }
                }
                Heard::Event(_) => whole_folder = true,
            }
            next = LONGEST_GATHERING
                .checked_sub(started.elapsed())
                .and_then(|missing| self.heard.recv_timeout(missing.min(QUIET)).ok());
        }
        match (whole_folder, paths.is_empty()) {
            (true, _) => Some(Changes::WholeFolder),
            (false, true) => None,
            (false, false) => Some(Changes::Paths(paths.into_iter().collect())),
        }
    }

    fn require_folder(&self) -> Result<(), Error> {
        match identity(&self.folder) {
            Ok(current) if current == self.identity => Ok(()),
            _ => Err(Error::FolderGone {
                path: self.folder.clone(),
            }),
        }
    }
}

fn is_draft_or_empty(inside: &Path) -> bool {
    let is_draft = |part: &OsStr| Path::new(part).extension() == Some(OsStr::new(DRAFT_EXTENSION));
    inside.as_os_str().is_empty() || inside.iter().any(is_draft)
}

fn path_macos_uses(folder: PathBuf, expected: (u64, u64)) -> PathBuf {
    let short = folder
        .strip_prefix(DATA_VOLUME)
        .map(|inside| Path::new("/").join(inside));
    match short {
        Ok(short) if identity(&short).is_ok_and(|it| it == expected) => short,
        _ => folder,
    }
}

fn identity(folder: &Path) -> io::Result<(u64, u64)> {
    fs::metadata(folder).map(|metadata| (metadata.dev(), metadata.ino()))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use notify::event::Flag;
    use notify::{Event, EventKind};

    use super::{Changes, FolderWatcher, Heard};

    #[test]
    fn when_macos_loses_events_the_whole_folder_has_to_be_looked_at() {
        let folder = tempfile::tempdir().unwrap();
        let mut watcher = FolderWatcher::open(folder.path()).unwrap();
        let path = watcher.real_folder.join("page.md");
        let event = Event::new(EventKind::Any).add_path(path);
        let lost = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        for event in [event, lost] {
            watcher.stopper.bell.send(Heard::Event(Ok(event))).unwrap();
        }
        let changes = watcher.wait(Duration::from_secs(5)).unwrap();
        assert_eq!(changes, Some(Changes::WholeFolder));
    }
}
