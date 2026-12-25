use std::path::PathBuf;

use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, format_bytes, pluralize,
};
use rookery_store::{Author, CopySummary, Effect, Library};
use serde_json::json;

use crate::AUTHOR;

pub(crate) const BACKUP: Subcommand = Subcommand {
    name: "backup",
    summary: "Copia a biblioteca inteira para outra pasta. Funciona com os apps abertos",
    arguments: &[Argument {
        name: "destino",
        required: true,
        summary: "Uma pasta vazia ou que ainda não existe",
    }],
    options: &[CommandOption::DRY_RUN],
    examples: &["rookery backup /Volumes/Disco/copia-de-dezembro"],
    run: run_backup,
};

fn run_backup(invocation: &Invocation) -> Result<Reply, Failure> {
    let destination = PathBuf::from(invocation.argument(0).unwrap_or_default());
    let effect = invocation.effect();
    let library =
        Library::open(invocation.library()?, Author::maintenance(AUTHOR))?.with_effect(effect);
    let copied = library.back_up_to(&destination, &invocation.progress("Copiando"))?;
    let verb = match effect {
        Effect::Apply => "Copiei",
        Effect::DryRun => "Copiaria",
    };
    let warnings = format_warnings(&copied);
    let reply = Reply::ok(
        json!({
            "applied": effect == Effect::Apply,
            "path": destination,
            "files": copied.originals,
            "bytes": copied.bytes,
            "missing": copied.missing,
            "altered": copied.altered,
        }),
        format!(
            "{verb} o banco e {} ({}) para {}{warnings}",
            pluralize(copied.originals, "arquivo", "arquivos"),
            format_bytes(copied.bytes),
            destination.display()
        ),
    );
    Ok(if warnings.is_empty() {
        reply
    } else {
        reply.with_code(Code::ProblemsFound)
    })
}

pub(crate) fn format_warnings(copied: &CopySummary) -> String {
    let warnings = [
        (
            copied.missing,
            "arquivo já não estava",
            "arquivos já não estavam",
        ),
        (
            copied.altered,
            "arquivo estava alterado",
            "arquivos estavam alterados",
        ),
    ];
    warnings
        .into_iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| {
            format!(
                "\n{} no lugar de origem. Veja com `rookery check`",
                pluralize(count, one, many)
            )
        })
        .collect()
}
