#![doc = include_str!("../../docs/publica/macos.md")]

mod erro;
mod pdf;
mod previa;

pub use erro::Falha;
pub use pdf::texto_do_pdf;
pub use previa::desenhar;
