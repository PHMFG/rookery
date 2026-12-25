The names and types of `rookery::update`, taken from the code. The `update.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Debug)]
pub enum Error {
    InvalidUrl(String),
    InvalidVersion(String),
    InvalidKey,
    NotInsideApp,
    TempFolder,
    AppMoved,
    AlreadyRunning,
    Canceled,
    NoResponse(String),
    Rejected {
        code: u16,
    },
    ResponseTooLarge {
        limit: u64,
    },
    UnreadableManifest(String),
    InvalidSignature,
    VersionMismatch {
        expected: Version,
        received: Version,
    },
    DownloadCutShort {
        received: u64,
        expected: u64,
    },
    TamperedPackage,
    InvalidPackage(String),
    DifferentApp {
        expected: String,
        received: String,
    },
    DifferentDeveloper(String),
    BrokenSeal(String),
    DiskWithoutSwap,
    DidNotReopen(Box<Error>),
    Program {
        name: &'static str,
        cause: String,
    },
    File {
        path: PathBuf,
        cause: io::Error,
    },
}
impl Error {
    pub fn next_step(&self) -> &'static str;
}
impl fmt::Display for Error {}

pub const MANIFEST_NAME: &str = "atualizacao.json";

#[derive(Debug)]
pub struct Ready { .. }
impl Ready {
    pub fn swap(self) -> Result<Swapped, Error>;
}

#[derive(Clone, Debug)]
pub struct Release { .. }
impl Release {
    pub fn version(&self) -> String;
    pub fn release_notes(&self) -> &str;
    pub const fn size(&self) -> u64;
}

pub const SIGNATURE_NAME: &str = "atualizacao.json.minisig";

#[derive(Debug)]
pub struct Swapped { .. }
impl Swapped {
    pub fn reopen(self, text: &str) -> Result<(), Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    OnLaunch,
    Scheduled,
}

#[derive(Clone, Debug)]
pub enum UpdateCheck {
    New(Box<Release>),
    UpToDate,
    Postponed,
    TooSoon,
    NoResponse,
}

#[derive(Clone, Copy, Debug)]
pub struct UpdateSettings<'a> {
    pub url: &'a str,
    pub version: &'a str,
    pub key: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStage {
    Downloading { received: u64, total: u64 },
    Extracting,
    Verifying,
    Installing,
}

#[derive(Clone, Debug)]
pub struct Updater { .. }
impl Updater {
    pub fn new(settings: &UpdateSettings<'_>, state: impl Into<PathBuf>) -> Result<Self, Error>;
    pub fn for_app(app: &Path, settings: &UpdateSettings<'_>, state: impl Into<PathBuf>) -> Result<Self, Error>;
    pub fn find(&self, trigger: Trigger, now: SystemTime) -> Result<UpdateCheck, Error>;
    pub fn postpone(&self, now: SystemTime) -> Result<(), Error>;
    pub fn download(&self, release: &Release, mut on_progress: impl FnMut(UpdateStage) -> ControlFlow<()>) -> Result<Ready, Error>;
    pub fn remove_leftovers(&self) -> Result<(), Error>;
    pub fn take_message(&self) -> Result<Option<String>, Error>;
}

pub fn describe(archive: &Path, release_notes: &str) -> Result<String, Error>;

pub fn package(app: &Path, archive: &Path) -> Result<(), Error>;
```
