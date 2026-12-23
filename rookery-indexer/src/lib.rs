#![doc = include_str!("../../docs/publica/indexer.md")]

#[cfg(feature = "programa")]
mod acervo;
#[cfg(feature = "programa")]
mod armazem;
#[cfg(feature = "programa")]
mod bancada;
mod cliente;
mod endereco;
mod erro;
#[cfg(feature = "programa")]
mod fila;
mod hexadecimal;
mod identidade;
#[cfg(feature = "programa")]
mod imagem;
#[cfg(feature = "programa")]
mod leitor;
#[cfg(feature = "programa")]
mod leitura;
#[cfg(feature = "programa")]
mod modelo;
#[cfg(feature = "programa")]
mod peneira;
#[cfg(feature = "programa")]
mod porta;
mod protocolo;
#[cfg(feature = "programa")]
mod servidor;
mod vetor;

pub use cliente::Cliente;
pub use erro::{Erro, Falha};
pub use identidade::Identidade;
pub use protocolo::{Achado, Conteudo, Danificado, Novo, Onde, Situacao};
pub use vetor::{NUMEROS, Vetor};

#[cfg(feature = "programa")]
pub use imagem::Imagem;
#[cfg(feature = "programa")]
pub use leitor::Leitor;
#[cfg(feature = "programa")]
pub use modelo::{Modelo, conferir_modelo};
#[cfg(feature = "programa")]
pub use servidor::programa;

const NAO_ABRIU: u8 = 2;
