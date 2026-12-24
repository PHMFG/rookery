#![doc = include_str!("../../docs/public/report.md")]

mod crash_report;
mod hook;

pub use crash_report::{Identidade, Relato, ler, pasta_do_usuario};
pub use hook::{instalar, tentar};
