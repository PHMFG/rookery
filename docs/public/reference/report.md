Os nomes e os tipos de `rookery::report`, tirados do código. O guia `report.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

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
