The names and types of `rookery::files`, taken from the code. The `files.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: ChangeId,
    pub at: i64,
    pub author: Option<String>,
    pub path: PathBuf,
    pub kind: ChangeKind,
    pub undoes: Option<ChangeId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChangeId(Uuid);
impl fmt::Display for ChangeId {}
impl TryFrom<String> for ChangeId {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeKind {
    Created {
        after: Revision,
    },
    Written {
        before: Revision,
        after: Revision,
    },
    Renamed {
        from: PathBuf,
        content: Option<Revision>,
    },
    MovedToTrash {
        content: Option<Revision>,
    },
    Restored {
        from: ChangeId,
        content: Option<Revision>,
    },
    Deleted {
        before: Revision,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changes {
    Paths(Vec<PathBuf>),
    WholeFolder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    pub bytes: Vec<u8>,
    pub revision: Revision,
}

#[derive(Debug)]
pub enum Error {
    File { path: PathBuf, cause: io::Error },
    Changed { path: PathBuf },
    FolderInUse { path: PathBuf },
    FolderGone { path: PathBuf },
    OutsideFolder { path: PathBuf },
    ChangeNotFound,
    DamagedVersion,
    UsedByNewerVersion,
}
impl Error {
    pub fn what_happened(&self) -> String;
    pub const fn next_step(&self) -> &'static str;
}
impl fmt::Display for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    Absent,
    Revision(Revision),
}

pub struct FolderWatcher { .. }
impl FolderWatcher {
    pub fn open(folder: impl AsRef<Path>) -> Result<Self, Error>;
    pub fn stopper(&self) -> Stopper;
    pub fn wait(&mut self, limit: Duration) -> Result<Option<Changes>, Error>;
}

impl History {
    pub fn move_to_trash(&mut self, path: impl AsRef<Path>, author: &str) -> Result<Change, Error>;
    pub fn trash(&self) -> Result<Vec<Change>, Error>;
    pub fn restore(&mut self, trashed: ChangeId, author: &str) -> Result<Change, Error>;
    pub fn empty_trash(&mut self, older_than: Duration) -> Result<Vec<Change>, Error>;
}
pub struct History { .. }
impl History {
    pub fn open(folder: impl AsRef<Path>, storage: impl AsRef<Path>) -> Result<Self, Error>;
    pub fn write(&mut self, path: impl AsRef<Path>, bytes: &[u8], expected: Expected, author: &str) -> Result<Option<Change>, Error>;
    pub fn amend(&mut self, change: ChangeId, bytes: &[u8]) -> Result<Change, Error>;
    pub fn notice(&mut self, path: impl AsRef<Path>) -> Result<Option<Change>, Error>;
    pub fn rename(&mut self, from: impl AsRef<Path>, to: impl AsRef<Path>, author: &str) -> Result<Change, Error>;
    pub fn changes(&mut self) -> Result<Vec<Change>, Error>;
    pub fn versions(&mut self, path: impl AsRef<Path>) -> Result<Vec<Change>, Error>;
    pub fn read_version(&self, revision: Revision) -> Result<Vec<u8>, Error>;
}
impl History {
    pub fn last_to_undo(&mut self, author: &str) -> Result<Option<Change>, Error>;
    pub fn undo(&mut self, change: ChangeId, author: &str) -> Result<Change, Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Revision([u8; 32]);
impl Revision {
    pub fn of(bytes: &[u8]) -> Self;
}
impl fmt::Display for Revision {}
impl TryFrom<String> for Revision {}

#[derive(Clone, Debug)]
pub struct Stopper { .. }
impl Stopper {
    pub fn stop(&self);
    pub fn is_stopped(&self) -> bool;
}

pub fn read(path: impl AsRef<Path>) -> Result<Contents, Error>;

pub fn write(path: impl AsRef<Path>, bytes: &[u8], expected: Expected) -> Result<Revision, Error>;
```
