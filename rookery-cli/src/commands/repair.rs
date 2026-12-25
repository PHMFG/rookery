use rookery_cli::{Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize};
use rookery_store::{Author, Effect, Problem, Recovery, format_day, repair};
use serde_json::{Value, json};

use crate::AUTHOR;
use crate::problems::{format_groups, group, to_json};

pub(crate) const REPAIR: Subcommand = Subcommand {
    name: "repair",
    summary: "Conserta o que a conferência achou, com uma cópia do banco antes. Pede os apps fechados",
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
        &invocation.progress("Consertando"),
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
    let data = json!({
        "applied": effect == Effect::Apply && !repairable.is_empty(),
        "backup": report.backup,
        "restored": report.recovery.as_ref().map_or(Ok(Value::Null), recovery_to_json)?,
        "changes": to_json(&repairable),
        "lost": to_json(&lost),
        "thumbnails_backup": report.set_aside_thumbnails,
        "orphan_thumbnails": report.rescued_thumbnails.as_ref().map(|rescued| json!({
            "path": rescued.folder,
            "count": rescued.count,
        })),
        "skipped": report.remaining,
    });
    let mut parts = Vec::new();
    if repairable.is_empty() {
        parts.push("Nada para consertar.".to_owned());
    } else {
        let title = match effect {
            Effect::DryRun => "O conserto faria isto:",
            Effect::Apply => "Consertado:",
        };
        parts.push(format!("{title}\n\n{}", format_groups(&repairable)));
    }
    if let Some(recovery) = &report.recovery {
        parts.push(format_recovery(recovery, effect)?);
    }
    if let Some(backup) = &report.backup {
        parts.push(format!("O banco de antes está em {}", backup.display()));
    }
    if let Some(thumbnails) = &report.set_aside_thumbnails {
        parts.push(format!(
            "As miniaturas danificadas ficaram guardadas, porque pode faltar o original de alguma foto:\n  {}",
            thumbnails.display()
        ));
    }
    if let Some(rescued) = &report.rescued_thumbnails {
        parts.push(format!(
            "{}, porque pode ser a única imagem de uma foto:\n  {}",
            pluralize(
                rescued.count,
                "miniatura sem original ficou guardada",
                "miniaturas sem original ficaram guardadas"
            ),
            rescued.folder.display()
        ));
    }
    if !lost.is_empty() {
        parts.push(format!(
            "Sem volta sem uma cópia:\n\n{}\n\nSe você tem uma: rookery restore <cópia>",
            format_groups(&lost)
        ));
    }
    if !report.remaining.is_empty() {
        let paths: Vec<String> = report
            .remaining
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        parts.push(format!(
            "Não consegui ler ou tirar, e ficou onde estava:\n\n{}\n\nVeja a permissão desses arquivos e rode de novo",
            paths.join("\n")
        ));
    }
    let reply = Reply::ok(data, parts.join("\n\n"));
    Ok(if lost.is_empty() && report.remaining.is_empty() {
        reply
    } else {
        reply.with_code(Code::ProblemsFound)
    })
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
    let nothing_returns = "pastas, etiquetas e nomes não voltam. Os arquivos que ainda estão na \
                      biblioteca entram na pasta Recuperados";
    Ok(match recovery {
        Recovery::Backup(backup) => format!(
            "O banco {} à cópia de {}, com {}:\n  {}",
            match effect {
                Effect::DryRun => "voltaria",
                Effect::Apply => "voltou",
            },
            format_day(backup.created_at)?,
            pluralize(backup.items, "item", "itens"),
            backup.path.display(),
        ),
        Recovery::EmptyBackup(_) => format!("Todas as cópias estão vazias: {nothing_returns}"),
        Recovery::NewDatabase => format!("Não há cópia que dê para abrir: {nothing_returns}"),
    })
}
