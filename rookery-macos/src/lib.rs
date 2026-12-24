#![doc = include_str!("../../docs/publica/macos.md")]

mod erro;
mod pdf;
mod pintura;
mod previa;

pub use erro::Falha;
pub use pdf::texto_do_pdf;
pub use pintura::Pintura;
pub use previa::{desenhar, pintar};
