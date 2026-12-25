#![doc = include_str!("../../docs/public/indexer.md")]

mod address;
mod client;
#[cfg(feature = "program")]
mod collection;
#[cfg(feature = "program")]
mod embedder;
mod error;
mod hex;
#[cfg(feature = "program")]
mod image;
mod item_key;
#[cfg(feature = "program")]
mod listener;
#[cfg(feature = "program")]
mod model;
mod protocol;
#[cfg(feature = "program")]
mod queue;
#[cfg(feature = "program")]
mod reading_desk;
#[cfg(feature = "program")]
mod server;
#[cfg(feature = "program")]
mod store;
mod vector;
#[cfg(feature = "program")]
mod vector_index;
#[cfg(feature = "program")]
mod workbench;

pub use client::Client;
pub use error::{Error, Failure};
pub use item_key::ItemKey;
pub use protocol::{Candidates, Content, DamagedItem, IndexStatus, Match, NewItem};
pub use vector::{DIMENSIONS, Vector};

#[cfg(feature = "program")]
pub use embedder::Embedder;
#[cfg(feature = "program")]
pub use image::DecodedImage;
#[cfg(feature = "program")]
pub use model::{Model, verify_model};
#[cfg(feature = "program")]
pub use server::run_program;

const EXIT_NOT_OPENED: u8 = 2;
