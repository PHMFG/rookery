#![doc = include_str!("../../docs/public/update.md")]

mod address;
mod archive;
mod download;
mod error;
mod github_release;
mod identity;
mod manifest;
mod network;
mod packaging;
mod reopen;
mod state;
mod swap;
mod updater;
mod workshop;

pub use download::UpdateStage;
pub use error::Error;
pub use manifest::{MANIFEST_NAME, Release, SIGNATURE_NAME};
pub use packaging::{describe, package};
pub use swap::{Ready, Swapped};
pub use updater::{Trigger, UpdateCheck, UpdateSettings, Updater};
