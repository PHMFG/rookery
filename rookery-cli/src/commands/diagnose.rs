use std::env::consts::ARCH;
use std::fs;

use rookery_cli::{
    Failure, Invocation, Reply, Subcommand, format_bytes, format_number, pluralize, table,
};
use rookery_report::{CrashReport, read_reports, user_folder};
use rookery_store::{CheckDepth, FileKind, Reader, Summary, check, format_day, in_use};
use serde_json::{Value, json};

use crate::VERSION;
use crate::problems::{format_groups, group, to_json};

const CRASHES_SHOWN: usize = 3;
const FUNCTIONS_SHOWN: usize = 12;

pub(crate) const DIAGNOSE: Subcommand = Subcommand {
    name: "diagnose",
    summary: "Escreve um texto para colar em uma issue, sem nome de arquivo, etiqueta nem conteúdo seu",
    arguments: &[],
    options: &[],
    examples: &["rookery diagnose", "rookery diagnose | pbcopy"],
    run: run_diagnose,
};

fn run_diagnose(invocation: &Invocation) -> Result<Reply, Failure> {
    let folder = invocation.library()?;
    let is_open = in_use(&folder);
    let summary = Reader::open(&folder).and_then(|reader| reader.summary());
    let report = check(&folder, CheckDepth::Quick, &|_, _| {});
    let crashes = user_folder().map_or_else(Vec::new, |folder| read_reports(&folder));
    let crashes = &crashes[..crashes.len().min(CRASHES_SHOWN)];
    let macos = macos_version();
    let (problems, check_text) = match &report {
        Ok(report) => {
            let groups = group(&report.problems);
            let text = if report.is_ok() {
                "tudo bem".to_owned()
            } else {
                format!("problemas\n{}", format_groups(&groups))
            };
            (to_json(&groups), text)
        }
        Err(error) => {
            let failure = error_code(error);
            (
                json!([{ "code": failure, "count": 1 }]),
                format!("falhou ({failure})"),
            )
        }
    };
    let library = match &summary {
        Ok(summary) => table(&rows(summary, is_open)),
        Err(error) => format!("  não abriu ({})", error_code(error)),
    };
    let text = format!(
        "rookery {VERSION}, macOS {macos}, {ARCH}\n\nBiblioteca\n{library}\n\n\
         Conferência rápida: {check_text}\n\n{}",
        format_crashes(crashes)
    );
    Ok(Reply::ok(
        json!({
            "rookery": VERSION,
            "macos": macos,
            "arch": ARCH,
            "in_use": is_open,
            "library": summary.ok().as_ref().map(summary_to_json),
            "problems": problems,
            "crashes": crashes.iter().map(crash_to_json).collect::<Vec<_>>(),
        }),
        text,
    ))
}

fn error_code(error: &rookery_store::Error) -> &'static str {
    use rookery_store::Error;
    match error {
        Error::Database(_) => "database",
        Error::File { .. } => "file",
        Error::AppTooOld { .. } => "app_too_old",
        Error::OutdatedFormat { .. } => "old_format",
        Error::LibraryNotFound { .. } => "library_not_found",
        Error::LibraryInUse => "library_in_use",
        Error::DiskFull { .. } => "disk_full",
        _ => "other",
    }
}

fn rows(summary: &Summary, is_open: bool) -> Vec<(&'static str, String)> {
    let kinds: Vec<String> = summary
        .by_kind
        .iter()
        .map(|(kind, count)| format!("{} {}", format_number(*count), kind_label(*kind)))
        .collect();
    vec![
        (
            "Formato",
            format!(
                "{} (mínimo {})",
                summary.format.current, summary.format.minimum
            ),
        ),
        ("Itens", format_number(summary.items)),
        ("Tipos", kinds.join(", ")),
        ("Lixeira", format_number(summary.trashed)),
        (
            "Organização",
            format!(
                "{} e {}",
                pluralize(summary.folders, "pasta", "pastas"),
                pluralize(summary.tags, "etiqueta", "etiquetas")
            ),
        ),
        (
            "Arquivos",
            format!(
                "{}, {}",
                format_number(summary.originals),
                format_bytes(summary.bytes)
            ),
        ),
        ("Banco", format_bytes(summary.database_bytes)),
        ("Miniaturas", format_bytes(summary.thumbnail_bytes)),
        ("Aberta", if is_open { "sim" } else { "não" }.to_owned()),
    ]
}

const fn kind_label(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Image => "imagens",
        FileKind::Video => "vídeos",
        FileKind::Audio => "áudios",
        FileKind::Font => "fontes",
        FileKind::Model3d => "modelos 3D",
        FileKind::Document => "documentos",
        FileKind::Other => "outros",
    }
}

fn format_crashes(crashes: &[CrashReport]) -> String {
    if crashes.is_empty() {
        return "Nenhuma queda guardada.".to_owned();
    }
    let formatted: Vec<String> = crashes
        .iter()
        .map(|crash| {
            let functions: Vec<&str> = crash
                .functions
                .iter()
                .take(FUNCTIONS_SHOWN)
                .map(String::as_str)
                .collect();
            format!(
                "{} {} em {}, {}:{}\n    {}",
                crash.app,
                crash.version,
                format_day(crash.at).unwrap_or_default(),
                crash.file,
                crash.line,
                functions.join("\n    ")
            )
        })
        .collect();
    format!("Últimas quedas\n  {}", formatted.join("\n  "))
}

fn crash_to_json(crash: &CrashReport) -> Value {
    json!({
        "app": crash.app,
        "version": crash.version,
        "day": format_day(crash.at).unwrap_or_default(),
        "file": crash.file,
        "line": crash.line,
        "functions": crash.functions,
    })
}

fn summary_to_json(summary: &Summary) -> Value {
    json!({
        "format": { "current": summary.format.current, "minimum": summary.format.minimum },
        "items": summary.items,
        "in_trash": summary.trashed,
        "folders": summary.folders,
        "tags": summary.tags,
        "files": summary.originals,
        "bytes": summary.bytes,
        "database_bytes": summary.database_bytes,
        "thumbnail_bytes": summary.thumbnail_bytes,
        "types": summary
            .by_kind
            .iter()
            .map(|(kind, count)| json!({ "type": kind, "count": count }))
            .collect::<Vec<_>>(),
    })
}

fn macos_version() -> String {
    fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
        .ok()
        .and_then(|plist| {
            let (_, after) = plist.split_once("<key>ProductVersion</key>")?;
            let (_, after) = after.split_once("<string>")?;
            Some(after.split_once("</string>")?.0.to_owned())
        })
        .unwrap_or_else(|| "desconhecido".to_owned())
}
