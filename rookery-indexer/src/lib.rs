#![doc = include_str!("../../docs/public/indexer.md")]

mod address;
mod client;
#[cfg(feature = "programa")]
mod collection;
#[cfg(feature = "programa")]
mod embedder;
mod error;
mod hex;
#[cfg(feature = "programa")]
mod image;
mod item_key;
#[cfg(feature = "programa")]
mod listener;
#[cfg(feature = "programa")]
mod model;
mod protocol;
#[cfg(feature = "programa")]
mod queue;
#[cfg(feature = "programa")]
mod reading_desk;
#[cfg(feature = "programa")]
mod server;
#[cfg(feature = "programa")]
mod store;
mod vector;
#[cfg(feature = "programa")]
mod vector_index;
#[cfg(feature = "programa")]
mod workbench;

pub use client::Client;
pub use error::{Error, Failure};
pub use item_key::ItemKey;
pub use protocol::{Candidates, Content, DamagedItem, IndexStatus, Match, NewItem};
pub use vector::{DIMENSIONS, Vector};

#[cfg(feature = "programa")]
pub use embedder::Embedder;
#[cfg(feature = "programa")]
pub use image::DecodedImage;
#[cfg(feature = "programa")]
pub use model::{Model, verify_model};
#[cfg(feature = "programa")]
pub use server::run_program;

const EXIT_NOT_OPENED: u8 = 2;
