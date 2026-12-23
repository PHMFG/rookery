use std::process::ExitCode;

use rookery_indexer::{Modelo, programa};

fn main() -> ExitCode {
    programa(|pasta| Ok(Box::new(Modelo::abrir(pasta)?)))
}
