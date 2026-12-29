use rookery_cli::{Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize};
use rookery_store::{Author, Effect, Problem, Recovery, format_day, repair};
use serde_json::{Value, json};

use crate::AUTHOR;
use crate::problems::{each_to_json, explain_unreadable, format_groups, group, to_json};

pub(crate) const REPAIR: Subcommand = Subcommand {
    name: "repair",
    summary: "Repairs what the check found, after backing up the database. Needs the apps closed",
    arguments: &[],
    options: &[CommandOption::DRY_RUN],
    examples: &["rookery repair --dry-run", "rookery repair"],
    run: run_repair,
};

fn run_repair(invocation: &Invocation) -> Result<Reply, Failure> {
    let effect = invocation.effect();
    let report = repair(
        &invocation.library()?,
        Author::maintenance(AUTHOR),
        effect,
        &invocation.progress("Repairing"),
    )?;
    let repairable = group(
        report
            .check
            .problems
            .iter()
            .filter(|problem| problem.is_repairable()),
    );
    let lost = group(report.check.problems.iter().filter(|problem| {
        matches!(
            problem,
            Problem::MissingOriginal { .. } | Problem::AlteredOriginal { .. }
        )
    }));
    let unreadable: Vec<Problem> = report
        .check
        .problems
        .iter()
        .filter(|problem| matches!(problem, Problem::UnreadableOriginal { .. }))
        .cloned()
        .collect();
    let data = json!({
        "applied": effect == Effect::Apply && !repairable.is_empty(),
        "backup": report.backup,
        "restored": report.recovery.as_ref().map_or(Ok(Value::Null), recovery_to_json)?,
        "changes": to_json(&repairable),
        "lost": to_json(&lost),
        "unreadable": each_to_json(&unreadable),
        "thumbnails_backup": report.set_aside_thumbnails,
        "orphan_thumbnails": report.rescued_thumbnails.as_ref().map(|rescued| json!({
            "path": rescued.folder,
            "count": rescued.count,
        })),
        "skipped": report.remaining,
    });
    let mut parts = Vec::new();
    if repairable.is_empty() {
        parts.push("Nothing to repair.".to_owned());
    } else {
        let title = match effect {
            Effect::DryRun => "The repair would do this:",
            Effect::Apply => "Repaired:",
        };
        parts.push(format!("{title}\n\n{}", format_groups(&repairable)));
    }
    if let Some(recovery) = &report.recovery {
        parts.push(format_recovery(recovery, effect)?);
    }
    if let Some(backup) = &report.backup {
        parts.push(format!("The previous database is in {}", backup.display()));
    }
    if let Some(thumbnails) = &report.set_aside_thumbnails {
        parts.push(format!(
            "The damaged thumbnails were kept, because the original of a photo may be missing:\n  {}",
            thumbnails.display()
        ));
    }
    if let Some(rescued) = &report.rescued_thumbnails {
        parts.push(format!(
            "{}:\n  {}",
            pluralize(
                rescued.count,
                "thumbnail without an original was kept, because it may be the only image of a photo",
                "thumbnails without an original were kept, because each may be the only image of a photo"
            ),
            rescued.folder.display()
        ));
    }
    if !lost.is_empty() {
        parts.push(format!(
            "Cannot come back without a backup:\n\n{}\n\nIf you have one: rookery restore <backup>",
            format_groups(&lost)
        ));
    }
    parts.extend(explain_unreadable(&unreadable));
    if !report.remaining.is_empty() {
        let paths: Vec<String> = report
            .remaining
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        parts.push(format!(
            "Could not read or remove these, so they stayed where they were:\n\n{}\n\nCheck the permissions of these files and run the repair again",
            paths.join("\n")
        ));
    }
    let reply = Reply::ok(data, parts.join("\n\n"));
    Ok(
        if lost.is_empty() && unreadable.is_empty() && report.remaining.is_empty() {
            reply
        } else {
            reply.with_code(Code::ProblemsFound)
        },
    )
}

fn recovery_to_json(recovery: &Recovery) -> Result<Value, Failure> {
    Ok(match recovery {
        Recovery::Backup(backup) => json!({
            "from": "copy",
            "path": backup.path,
            "date": format_day(backup.created_at)?,
            "items": backup.items,
        }),
        Recovery::EmptyBackup(path) => json!({ "from": "empty_copy", "path": path }),
        Recovery::NewDatabase => json!({ "from": "nothing" }),
    })
}

fn format_recovery(recovery: &Recovery, effect: Effect) -> Result<String, Failure> {
    let nothing_returns = "folders, tags, and names do not come back. The files still in the \
                      library go into the Recovered folder";
    Ok(match recovery {
        Recovery::Backup(backup) => format!(
            "The database {} to the backup from {}, with {}:\n  {}",
            match effect {
                Effect::DryRun => "would go back",
                Effect::Apply => "went back",
            },
            format_day(backup.created_at)?,
            pluralize(backup.items, "item", "items"),
            backup.path.display(),
        ),
        Recovery::EmptyBackup(_) => format!("All backups are empty: {nothing_returns}"),
        Recovery::NewDatabase => format!("No backup can be opened: {nothing_returns}"),
    })
}
