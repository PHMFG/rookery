Os nomes e os tipos de `rookery_macos`, tirados do código. O guia `macos.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview(String),
    TimedOut,
}
impl fmt::Display for Failure {}

pub fn draw(source: &Path, destination: &Path, side: u32, timeout: Duration) -> Result<(), Failure>;

pub fn paint(source: &Path, side: u32, timeout: Duration) -> Result<Bitmap, Failure>;

pub fn pdf_text(source: &Path, max_chars: usize) -> Option<String>;
```
