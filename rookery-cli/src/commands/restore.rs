use std::path::PathBuf;

use rookery_cli::{
    Argument, Code, CommandOption, Failure, Invocation, Reply, Subcommand, format_bytes, pluralize,
};
use rookery_store::{Effect, restore};
use serde_json::json;

use super::backup::format_warnings;

pub(crate) const RESTORE: Subcommand = Subcommand {
    name: "restore",
    summary: "Restores the library from a backup. The current database is saved first, and no file is deleted",
    arguments: &[Argument {
        name: "backup",
        required: true,
        summary: "The folder made by backup, or a database from the backups folder",
    }],
    options: &[CommandOption::DRY_RUN],
    examples: &[
        "rookery restore /Volumes/Disk/december-backup --dry-run",
        "rookery restore ~/my-library/backups/dia-2026-12-21.db",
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
        &invocation.progress("Restoring"),
    )?;
    let verb = match effect {
        Effect::Apply => "Restored",
        Effect::DryRun => "Would restore",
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
            "{verb} the backup {}, with {} ({}) that the library did not have.{warnings}\nCheck with `rookery check`",
            backup.display(),
            pluralize(copied.originals, "file", "files"),
            format_bytes(copied.bytes),
        ),
    );
    Ok(if warnings.is_empty() {
        reply
    } else {
        reply.with_code(Code::ProblemsFound)
    })
}
