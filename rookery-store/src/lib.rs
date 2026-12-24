#![doc = include_str!("../../docs/public/store.md")]

mod annotation;
mod app_data;
mod author;
mod backup;
mod calendar;
mod changeset;
mod check;
mod cleanup;
mod colors;
mod connection;
mod database;
mod disk_space;
mod duplicates;
mod error;
mod history;
mod ids;
mod kind;
mod library;
mod location;
mod migration;
mod names;
mod organize;
mod original;
mod parallel;
mod prepare;
mod query;
mod reader;
mod rebuild;
mod repair;
mod rescued;
mod signature;
mod summary;
mod text_folding;
mod undo;
mod watcher;

pub use annotation::{Anotacao, Ponto};
pub use author::{Autor, Porta};
pub use backup::{CopiaDoBanco, Copiado, Volta, restaurar};
pub use calendar::{Periodo, dia_escrito};
pub use check::{Exame, Problema, Rigor, examinar};
pub use cleanup::{Limpeza, PRAZO_DA_LIXEIRA};
pub use colors::Tom;
pub use duplicates::{Repeticao, Repetidos};
pub use error::Erro;
pub use history::{Efeito, Gesto};
pub use ids::{
    AnotacaoId, BibliotecaId, ConsultaId, EtiquetaId, Impressao, ItemId, Ordem, PastaId,
};
pub use kind::{Situacao, Tipo};
pub use library::{Biblioteca, Guardado};
pub use location::{Ajustes, Endereco};
pub use migration::Formato;
pub use names::Nomes;
pub use organize::Avaliacao;
pub use parallel::{Progresso, em_paralelo};
pub use prepare::{LADO_DA_MINIATURA, Preparado};
pub use query::{Consulta, Juncao, Lugar, Ordenacao, Regra};
pub use reader::{
    Acao, ConsultaSalva, Entrada, Etiqueta, Ficha, Leitor, Mudanca, Operacao, Pasta, Referencia,
};
pub use rebuild::Quais;
pub use repair::{Conserto, consertar};
pub use rescued::MiniaturasSalvas;
pub use summary::{Resumo, Visita, em_uso};
pub use text_folding::simplificar;
pub use watcher::Vigia;
