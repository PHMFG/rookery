Os nomes e os tipos de `rookery_macos`, tirados do código. O guia `macos.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    SemPrevia(String),
    Demorou,
}
impl fmt::Display for Falha {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pintura {
    pub largura: u32,
    pub altura: u32,
    pub rgba: Vec<u8>,
}

pub fn desenhar(origem: &Path, destino: &Path, lado: u32, prazo: Duration) -> Result<(), Falha>;

pub fn pintar(origem: &Path, lado: u32, prazo: Duration) -> Result<Pintura, Falha>;

pub fn texto_do_pdf(origem: &Path, letras: usize) -> Option<String>;
```
