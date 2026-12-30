The names and types of `rookery::cli`, taken from the code. The `cli.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
pub struct Argument {
    pub name: &'static str,
    pub required: bool,
    pub summary: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Success,
    ProblemsFound,
    UsageError,
    LibraryNotFound,
    LibraryInUse,
    AppTooOld,
    DiskFull,
    File,
    Database,
    NotFound,
    Conflict,
    MadeByTestVersion,
}
impl Code {
    pub const fn number(self) -> u8;
    pub const fn name(self) -> &'static str;
    pub const fn meaning(self) -> &'static str;
}

pub struct CommandOption {
    pub name: &'static str,
    pub value: Option<&'static str>,
    pub summary: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: Code,
    pub message: String,
    pub next_step: String,
}
impl Failure {
    pub fn new(code: Code, message: impl Into<String>, next_step: impl Into<String>) -> Self;
}
impl From<Error> for Failure {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Invocation { .. }
impl Invocation {
    pub fn argument(&self, position: usize) -> Option<&str>;
    pub fn has(&self, option: &str) -> bool;
    pub fn value(&self, option: &str) -> Option<&str>;
    pub fn values(&self, option: &str) -> impl Iterator<Item = &str>;
    pub fn number(&self, option: &str, fallback: usize) -> Result<usize, Failure>;
    pub fn effect(&self) -> Effect;
    pub fn library(&self) -> Result<PathBuf, Failure>;
    pub fn progress(&self, activity: &str) -> impl Fn(usize, usize) + Sync;
}

pub struct Program {
    pub name: &'static str,
    pub version: &'static str,
    pub summary: &'static str,
    pub commands: &'static [Subcommand],
}
impl Program {
    pub fn run(&self, args: impl IntoIterator<Item = String>) -> ExitCode;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub data: Value,
    pub text: String,
    pub code: Code,
}
impl Reply {
    pub fn ok(data: Value, text: impl Into<String>) -> Self;
    pub fn with_code(self, code: Code) -> Self;
}

pub struct Subcommand {
    pub name: &'static str,
    pub summary: &'static str,
    pub arguments: &'static [Argument],
    pub options: &'static [CommandOption],
    pub examples: &'static [&'static str],
    pub run: fn(&Invocation) -> Result<Reply, Failure>,
}

pub fn create_sample(folder: &Path, author: Author, items: usize, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<Library, Error>;

pub fn format_bytes(bytes: u64) -> String;

pub fn format_number(number: impl TryInto<u64>) -> String;

pub fn pluralize(count: usize, one: &str, many: &str) -> String;

pub fn table(rows: &[(&str, String)]) -> String;
```
