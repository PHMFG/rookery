#![doc = include_str!("../../docs/public/cli.md")]

mod format;
mod help;
mod invocation;
mod program;
mod reply;
mod sample;

pub use format::{contar, escrever_bytes, escrever_numero, tabela};
pub use invocation::Pedido;
pub use program::{Argumento, Comando, Opcao, Programa};
pub use reply::{Codigo, Falha, Resposta};
pub use sample::criar_amostra;
