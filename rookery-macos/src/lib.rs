#![doc = include_str!("../../docs/public/macos.md")]

mod bitmap;
mod error;
mod pdf;
mod preview;

pub use bitmap::Bitmap;
pub use error::Failure;
pub use pdf::pdf_text;
pub use preview::{draw, paint};
