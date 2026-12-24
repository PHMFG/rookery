use std::process::ExitCode;

use rookery_indexer::{Model, run_program};

fn main() -> ExitCode {
    run_program(|folder| Ok(Box::new(Model::open(folder)?)))
}
