#![doc = include_str!("../../docs/publica/update.md")]

mod anuncio;
mod atualizador;
mod download;
mod endereco;
mod erro;
mod estado;
mod identidade;
mod montagem;
mod oficina;
mod pacote;
mod publicacao;
mod reabertura;
mod rede;
mod troca;

pub use anuncio::{NOME_DA_ASSINATURA, NOME_DO_ANUNCIO, Novidade};
pub use atualizador::{Ajustes, Atualizador, Ocasiao, Procura};
pub use download::Andamento;
pub use erro::Erro;
pub use montagem::{descrever, empacotar};
pub use troca::{Pronta, Trocada};
