use std::path::PathBuf;

use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, format_bytes, pluralize,
};
use rookery_store::{Effect, restore};
use serde_json::json;

use super::backup::format_warnings;

pub(crate) const RESTORE: Subcommand = Subcommand {
    name: "restore",
    summary: "Volta a biblioteca a uma cópia. O banco atual é guardado antes, e nenhum arquivo é apagado",
    arguments: &[Argument {
        name: "cópia",
        required: true,
        summary: "A pasta feita pelo backup, ou um banco da pasta copias",
    }],
    options: &[CommandOption::DRY_RUN],
    examples: &[
        "rookery restore /Volumes/Disco/copia-de-dezembro --dry-run",
        "rookery restore ~/Biblioteca/copias/dia-2026-12-21.db",
    ],
    run: run_restore,
};

fn run_restore(invocation: &Invocation) -> Result<Reply, Failure> {
    let backup = PathBuf::from(invocation.argument(0).unwrap_or_default());
    let effect = invocation.effect();
    let copied = restore(
        &invocation.library()?,
        &backup,
        effect,
        &invocation.progress("Restaurando"),
    )?;
    let verb = match effect {
        Effect::Apply => "Voltei",
        Effect::DryRun => "Voltaria",
    };
    let warnings = format_warnings(&copied);
    let reply = Reply::ok(
        json!({
            "applied": effect == Effect::Apply,
            "path": backup,
            "files": copied.originals,
            "bytes": copied.bytes,
            "missing": copied.missing,
            "altered": copied.altered,
        }),
        format!(
            "{verb} à cópia {}, com {} ({}) que a biblioteca não tinha.{warnings}\nConfira com `rookery check`",
            backup.display(),
            pluralize(copied.originals, "arquivo", "arquivos"),
            format_bytes(copied.bytes),
        ),
    );
    Ok(if warnings.is_empty() {
        reply
    } else {
        reply.with_code(Code::ProblemsFound)
    })
}
