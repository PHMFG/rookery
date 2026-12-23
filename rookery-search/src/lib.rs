#![doc = include_str!("../../docs/publica/search.md")]

mod corte;
mod filtro;
mod indexador;
mod indice;
mod leitura;
mod nomes;
mod pesquisa;
mod sincronia;

pub use indice::{Falta, Indice, Leitura, ParaLer, Semelhante};
pub use leitura::{Aviso, Escrito, Filtro, ler};
pub use pesquisa::{Achado, Modo, Motivo, Pesquisa, Resultado, parecidos, pesquisar, porque};
pub use sincronia::por_em_dia;
