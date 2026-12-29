#![doc = include_str!("../../docs/public/files.md")]

mod contents;
mod error;
mod folder_lock;
mod replace;
mod write;

pub use contents::{Contents, Revision, read};
pub use error::Error;
pub use write::{Expected, write};
