#![doc = include_str!("../../docs/publica/store.md")]

mod anotacao;
mod assinatura;
mod autor;
mod aviso;
mod banco;
mod biblioteca;
mod calendario;
mod conexao;
mod conserto;
mod consulta;
mod copia;
mod cores;
mod dados;
mod endereco;
mod erro;
mod espaco;
mod exame;
mod historico;
mod identidade;
mod leitura;
mod limpeza;
mod migracao;
mod mudancas;
mod nomes;
mod organizacao;
mod original;
mod paralelo;
mod preparo;
mod refazer;
mod repetidos;
mod resumo;
mod salvas;
mod simples;
mod tipo;
mod volta;

pub use anotacao::{Anotacao, Ponto};
pub use autor::{Autor, Porta};
pub use aviso::Vigia;
pub use biblioteca::{Biblioteca, Guardado};
pub use calendario::{Periodo, dia_escrito};
pub use conserto::{Conserto, consertar};
pub use consulta::{Consulta, Juncao, Lugar, Ordenacao, Regra};
pub use copia::{CopiaDoBanco, Copiado, Volta, restaurar};
pub use cores::Tom;
pub use endereco::{Ajustes, Endereco};
pub use erro::Erro;
pub use exame::{Exame, Problema, Rigor, examinar};
pub use historico::{Efeito, Gesto};
pub use identidade::{
    AnotacaoId, BibliotecaId, ConsultaId, EtiquetaId, Impressao, ItemId, Ordem, PastaId,
};
pub use leitura::{
    Acao, ConsultaSalva, Entrada, Etiqueta, Ficha, Leitor, Mudanca, Operacao, Pasta, Referencia,
};
pub use limpeza::{Limpeza, PRAZO_DA_LIXEIRA};
pub use migracao::Formato;
pub use nomes::Nomes;
pub use organizacao::Avaliacao;
pub use paralelo::{Progresso, em_paralelo};
pub use preparo::{LADO_DA_MINIATURA, Preparado};
pub use refazer::Quais;
pub use repetidos::{Repeticao, Repetidos};
pub use resumo::{Resumo, Visita, em_uso};
pub use salvas::MiniaturasSalvas;
pub use simples::simplificar;
pub use tipo::{Situacao, Tipo};
