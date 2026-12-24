Os nomes e os tipos de `rookery::preview`, tirados do código. O guia `preview.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Debug)]
pub struct Drawing {
    pub image: DynamicImage,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview,
    Damaged(String),
}
impl fmt::Display for Failure {}

pub fn open(path: &Path, side: u32) -> Result<Drawing, Failure>;
```
