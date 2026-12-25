use rookery_cli::{Code, CommandOption, Failure, Invocation, Reply, Subcommand, pluralize};
use rookery_store::{CheckDepth, CheckReport, DatabaseBackup, Problem, Reader, check, format_day};
use serde_json::{Value, json};

use crate::problems::{each_to_json, format_groups, group, to_json};

pub(crate) const CHECK: Subcommand = Subcommand {
    name: "check",
    summary: "Diz se está tudo bem com a biblioteca. Não muda nada e funciona com os apps abertos",
    arguments: &[],
    options: &[CommandOption {
        name: "quick",
        value: None,
        summary: "Confere só o tamanho dos arquivos, sem ler o conteúdo",
    }],
    examples: &["rookery check", "rookery check --quick --json"],
    run: run_check,
};

const HOW_TO_SWITCH: &str = "\nPara trocar a atual por ela: rookery restore <cópia>. \
                           O banco atual é guardado antes.";

fn run_check(invocation: &Invocation) -> Result<Reply, Failure> {
    let depth = if invocation.has("quick") {
        CheckDepth::Quick
    } else {
        CheckDepth::Full
    };
    let folder = invocation.library()?;
    let report = check(&folder, depth, &invocation.progress("Conferindo"))?;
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
            format!("Tudo bem. {} conferidos.{warning}", format_totals(&report)),
        ));
    }
    let next_step = if report.problems.iter().any(Problem::is_repairable) {
        "Para ver o que o conserto faria: rookery repair --dry-run"
    } else {
        "O que falta só volta de uma cópia: rookery restore <cópia>"
    };
    let wait_hint = if report.problems.contains(&Problem::DamagedDatabase) {
        "Se a pasta ainda está sendo copiada ou sincronizada, espere terminar e confira de novo.\n"
    } else {
        ""
    };
    let text = format!(
        "{} em {}.\n\n{}\n\n{wait_hint}{next_step}{warning}",
        pluralize(
            report.problems.len(),
            "problema encontrado",
            "problemas encontrados"
        ),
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
        "\n\nAviso: aqui há uma cópia de outra biblioteca, de {}, com {}:\n  {}",
        format_day(backup.created_at)?,
        pluralize(backup.items, "item", "itens"),
        backup.path.display(),
    ))
}

fn format_totals(report: &CheckReport) -> String {
    format!(
        "{} e {}",
        pluralize(report.items, "item", "itens"),
        pluralize(report.originals, "arquivo", "arquivos")
    )
}
