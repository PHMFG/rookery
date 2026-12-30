#![doc = include_str!("../../docs/public/files.md")]

mod contents;
mod error;
mod folder_lock;
mod folder_watcher;
mod replace;
mod write;

pub use contents::{Contents, Revision, read};
pub use error::Error;
pub use folder_watcher::{Changes, FolderWatcher, Stopper};
pub use write::{Expected, write};
