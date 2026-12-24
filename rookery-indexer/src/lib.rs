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

pub use client::Cliente;
pub use error::{Erro, Falha};
pub use item_key::Identidade;
pub use protocol::{Achado, Conteudo, Danificado, Novo, Onde, Situacao};
pub use vector::{NUMEROS, Vetor};

#[cfg(feature = "programa")]
pub use embedder::Leitor;
#[cfg(feature = "programa")]
pub use image::Imagem;
#[cfg(feature = "programa")]
pub use model::{Modelo, conferir_modelo};
#[cfg(feature = "programa")]
pub use server::programa;

const NAO_ABRIU: u8 = 2;
