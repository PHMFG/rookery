The names and types of `rookery::report`, taken from the code. The `report.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdentity {
    pub app: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashReport {
    pub app: String,
    pub version: String,
    pub at: i64,
    pub file: String,
    pub line: u32,
    pub functions: Vec<String>,
}

pub fn catch_panic<T>(action: impl FnOnce() -> T) -> Option<T>;

pub fn install(identity: AppIdentity, folder: PathBuf);

pub fn read_reports(folder: &Path) -> Vec<CrashReport>;

pub fn user_folder() -> Option<PathBuf>;
```
