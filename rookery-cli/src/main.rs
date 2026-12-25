mod commands;
mod problems;

use std::process::ExitCode;

use rookery_cli::Program;
use rookery_report::{AppIdentity, install, user_folder};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTHOR: &str = "rookery";

const ROOKERY: Program = Program {
    name: "rookery",
    version: VERSION,
    summary: "Looks after the library: checks, repairs, backs up, and restores.",
    commands: &[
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
    if let Some(folder) = user_folder() {
        let identity = AppIdentity {
            app: AUTHOR.to_owned(),
            version: VERSION.to_owned(),
        };
        install(identity, folder);
    }
    ROOKERY.run(std::env::args().skip(1))
}
