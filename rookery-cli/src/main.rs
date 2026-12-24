mod commands;
mod problems;

use std::process::ExitCode;

use rookery_cli::Programa;
use rookery_report::{Identidade, instalar, pasta_do_usuario};

const VERSAO: &str = env!("CARGO_PKG_VERSION");
const AUTOR: &str = "rookery";

const ROOKERY: Programa = Programa {
    nome: "rookery",
    versao: VERSAO,
    resumo: "Cuida da biblioteca: confere, conserta, copia e restaura.",
    comandos: &[
        commands::check::CHECK,
        commands::status::STATUS,
        commands::repair::REPAIR,
        commands::rebuild::REBUILD,
        commands::backup::BACKUP,
        commands::restore::RESTORE,
        commands::diagnose::DIAGNOSE,
        commands::sample::SAMPLE,
    ],
};

fn main() -> ExitCode {
    if let Some(pasta) = pasta_do_usuario() {
        let identidade = Identidade {
            app: AUTOR.to_owned(),
            versao: VERSAO.to_owned(),
        };
        instalar(identidade, pasta);
    }
    ROOKERY.rodar(std::env::args().skip(1))
}
