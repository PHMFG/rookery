Os nomes e os tipos de `rookery::preview`, tirados do código. O guia `preview.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Debug)]
pub struct Desenho {
    pub imagem: DynamicImage,
    pub largura: u32,
    pub altura: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    SemPrevia,
    Danificado(String),
}
impl fmt::Display for Falha {}

pub fn abrir(caminho: &Path, lado: u32) -> Result<Desenho, Falha>;
```
