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

pub use download::Andamento;
pub use error::Erro;
pub use manifest::{NOME_DA_ASSINATURA, NOME_DO_ANUNCIO, Novidade};
pub use packaging::{descrever, empacotar};
pub use swap::{Pronta, Trocada};
pub use updater::{Ajustes, Atualizador, Ocasiao, Procura};
