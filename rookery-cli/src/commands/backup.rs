use std::path::PathBuf;

use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, format_bytes, pluralize,
};
use rookery_store::{Author, CopySummary, Effect, Library};
use serde_json::json;

use crate::AUTHOR;

pub(crate) const BACKUP: Subcommand = Subcommand {
    name: "backup",
    summary: "Copies the whole library to another folder. Works with the apps open",
    arguments: &[Argument {
        name: "destination",
        required: true,
        summary: "An empty folder or one that does not exist yet",
    }],
    options: &[CommandOption::DRY_RUN],
    examples: &["rookery backup /Volumes/Disk/december-backup"],
    run: run_backup,
};

fn run_backup(invocation: &Invocation) -> Result<Reply, Failure> {
    let destination = PathBuf::from(invocation.argument(0).unwrap_or_default());
    let effect = invocation.effect();
    let library =
        Library::open(invocation.library()?, Author::maintenance(AUTHOR))?.with_effect(effect);
    let copied = library.back_up_to(&destination, &invocation.progress("Copying"))?;
    let verb = match effect {
        Effect::Apply => "Copied",
        Effect::DryRun => "Would copy",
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
            "{verb} the database and {} ({}) to {}{warnings}",
            pluralize(copied.originals, "file", "files"),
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
            "file was already missing",
            "files were already missing",
        ),
        (
            copied.altered,
            "file had been changed",
            "files had been changed",
        ),
    ];
    warnings
        .into_iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| {
            format!(
                "\n{} at the source. See with `rookery check`",
                pluralize(count, one, many)
            )
        })
        .collect()
}
