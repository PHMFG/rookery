use rookery_cli::{Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize};
use rookery_store::{CheckDepth, CheckReport, DatabaseBackup, Problem, Reader, check, format_day};
use serde_json::{Value, json};

use crate::problems::{each_to_json, explain_unreadable, format_groups, group, to_json};

pub(crate) const CHECK: Subcommand = Subcommand {
    name: "check",
    summary: "Says whether the library is all right. Changes nothing and works with the apps open",
    arguments: &[],
    options: &[CommandOption {
        name: "quick",
        value: None,
        summary: "Checks only the size of the files, without reading their content",
    }],
    examples: &["rookery check", "rookery check --quick --json"],
    run: run_check,
};

const HOW_TO_SWITCH: &str = "\nTo replace the current one with it: rookery restore <backup>. \
                           The current database is saved first.";

fn run_check(invocation: &Invocation) -> Result<Reply, Failure> {
    let depth = if invocation.has("quick") {
        CheckDepth::Quick
    } else {
        CheckDepth::Full
    };
    let folder = invocation.library()?;
    let report = check(&folder, depth, &invocation.progress("Checking"))?;
    let backup = Reader::open(&folder)
        .and_then(|reader| reader.backup_from_another_library())
        .unwrap_or_default();
    let groups = group(&report.problems);
    let data = json!({
        "healthy": report.is_ok(),
        "items": report.items,
        "files": report.originals,
        "bytes": report.bytes,
        "summary": to_json(&groups),
        "problems": each_to_json(&report.problems),
        "other_library_copy": backup.as_ref().map_or(Ok(Value::Null), backup_to_json)?,
    });
    let mut warning = backup
        .as_ref()
        .map_or(Ok(String::new()), warn_about_backup)?;
    let restarted = |problem| matches!(problem, &Problem::RestartedEmpty { .. });
    if backup.is_some() && !report.problems.iter().any(restarted) {
        warning.push_str(HOW_TO_SWITCH);
    }
    if report.is_ok() {
        return Ok(Reply::ok(
            data,
            format!("All good. Checked {}.{warning}", format_totals(&report)),
        ));
    }
    let is_lost = |problem: &Problem| {
        matches!(
            problem,
            Problem::MissingOriginal { .. } | Problem::AlteredOriginal { .. }
        )
    };
    let repairable = report.problems.iter().any(Problem::is_repairable);
    let next_steps: Vec<String> = [
        explain_unreadable(&report.problems),
        repairable.then(|| "To see what the repair would do: rookery repair --dry-run".to_owned()),
        (!repairable && report.problems.iter().any(is_lost)).then(|| {
            "What is missing only comes back from a backup: rookery restore <backup>".to_owned()
        }),
    ]
    .into_iter()
    .flatten()
    .collect();
    let next_step = next_steps.join("\n\n");
    let wait_hint = if report.problems.contains(&Problem::DamagedDatabase) {
        "If the folder is still being copied or synced, wait for it to finish and check again.\n"
    } else {
        ""
    };
    let text = format!(
        "{} in {}.\n\n{}\n\n{wait_hint}{next_step}{warning}",
        pluralize(report.problems.len(), "problem found", "problems found"),
        format_totals(&report),
        format_groups(&groups),
    );
    Ok(Reply::ok(data, text).with_code(Code::ProblemsFound))
}

fn backup_to_json(backup: &DatabaseBackup) -> Result<Value, Failure> {
    Ok(json!({
        "path": backup.path,
        "date": format_day(backup.created_at)?,
        "items": backup.items,
    }))
}

fn warn_about_backup(backup: &DatabaseBackup) -> Result<String, Failure> {
    Ok(format!(
        "\n\nWarning: there is a backup of another library here, from {}, with {}:\n  {}",
        format_day(backup.created_at)?,
        pluralize(backup.items, "item", "items"),
        backup.path.display(),
    ))
}

fn format_totals(report: &CheckReport) -> String {
    format!(
        "{} and {}",
        pluralize(report.items, "item", "items"),
        pluralize(report.originals, "file", "files")
    )
}
