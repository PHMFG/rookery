#![doc = include_str!("../../docs/publica/report.md")]

mod gancho;
mod relato;

pub use gancho::{instalar, tentar};
pub use relato::{Identidade, Relato, ler, pasta_do_usuario};
