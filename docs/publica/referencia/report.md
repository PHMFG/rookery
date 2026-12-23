Os nomes e os tipos de `rookery::report`, tirados do código. O guia `report.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identidade {
    pub app: String,
    pub versao: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relato {
    pub app: String,
    pub versao: String,
    pub em: i64,
    pub arquivo: String,
    pub linha: u32,
    pub funcoes: Vec<String>,
}

pub fn instalar(identidade: Identidade, pasta: PathBuf);

pub fn ler(pasta: &Path) -> Vec<Relato>;

pub fn pasta_do_usuario() -> Option<PathBuf>;

pub fn tentar<T>(fazer: impl FnOnce() -> T) -> Option<T>;
```
