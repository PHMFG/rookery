The names and types of `rookery::files`, taken from the code. The `files.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Revision([u8; 32]);
impl fmt::Display for Revision {}

#[derive(Clone, Debug)]
pub struct Stopper { .. }
impl Stopper {
    pub fn stop(&self);
    pub fn is_stopped(&self) -> bool;
}

pub fn read(path: impl AsRef<Path>) -> Result<Contents, Error>;

pub fn write(path: impl AsRef<Path>, bytes: &[u8], expected: Expected) -> Result<Revision, Error>;
```
