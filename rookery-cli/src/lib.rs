#![doc = include_str!("../../docs/publica/cli.md")]

mod ajuda;
mod amostra;
mod escrita;
mod pedido;
mod programa;
mod resposta;

pub use amostra::criar_amostra;
pub use escrita::{contar, escrever_bytes, escrever_numero, tabela};
pub use pedido::Pedido;
pub use programa::{Argumento, Comando, Opcao, Programa};
pub use resposta::{Codigo, Falha, Resposta};
