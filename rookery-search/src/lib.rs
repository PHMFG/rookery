#![doc = include_str!("../../docs/public/search.md")]

mod client;
mod filter;
mod index;
mod parse;
mod search;
mod split;
mod sync;
mod vocabulary;

pub use index::{Falta, Indice, Leitura, ParaLer, Semelhante};
pub use parse::{Aviso, Escrito, Filtro, ler};
pub use search::{Achado, Modo, Motivo, Pesquisa, Resultado, parecidos, pesquisar, porque};
pub use sync::por_em_dia;
