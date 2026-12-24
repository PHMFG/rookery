#![doc = include_str!("../../docs/public/macos.md")]

mod bitmap;
mod error;
mod pdf;
mod preview;

pub use bitmap::Pintura;
pub use error::Falha;
pub use pdf::texto_do_pdf;
pub use preview::{desenhar, pintar};
