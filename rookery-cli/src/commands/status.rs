use rookery_cli::{
    Failure, Invocation, Reply, Subcommand, format_bytes, format_number, pluralize, table,
};
use rookery_store::{AppVisit, Reader, Summary, format_day, in_use};
use serde_json::json;

pub(crate) const STATUS: Subcommand = Subcommand {
    name: "status",
    summary: "Shows where the library is, its size, its version, and which apps can open it",
    arguments: &[],
    options: &[],
    examples: &["rookery status", "rookery status --json"],
    run: run_status,
};

fn run_status(invocation: &Invocation) -> Result<Reply, Failure> {
    let folder = invocation.library()?;
    let is_open = in_use(&folder);
    let reader = Reader::open(&folder)?;
    let summary = reader.summary()?;
    let data = json!({
        "path": reader.folder(),
        "id": reader.id()?,
        "in_use": is_open,
        "format": { "current": summary.format.current, "minimum": summary.format.minimum },
        "items": summary.items,
        "in_trash": summary.trashed,
        "folders": summary.folders,
        "tags": summary.tags,
        "files": summary.originals,
        "bytes": summary.bytes,
        "database_bytes": summary.database_bytes,
        "thumbnail_bytes": summary.thumbnail_bytes,
        "apps": summary.apps.iter().map(app_to_json).collect::<Vec<_>>(),
    });
    let text = format!(
        "Library in {}\n\n{}{}",
        reader.folder().display(),
        table(&rows(&summary, is_open)),
        apps(&summary.apps),
    );
    Ok(Reply::ok(data, text))
}

fn rows(summary: &Summary, is_open: bool) -> [(&'static str, String); 6] {
    [
        (
            "Items",
            format!(
                "{}, plus {} in Trash",
                format_number(summary.items),
                format_number(summary.trashed)
            ),
        ),
        (
            "Files",
            format!(
                "{}, {}",
                format_number(summary.originals),
                format_bytes(summary.bytes)
            ),
        ),
        (
            "Organization",
            format!(
                "{} and {}",
                pluralize(summary.folders, "folder", "folders"),
                pluralize(summary.tags, "tag", "tags")
            ),
        ),
        (
            "Database",
            format!(
                "{}, plus {} of thumbnails",
                format_bytes(summary.database_bytes),
                format_bytes(summary.thumbnail_bytes)
            ),
        ),
        (
            "Format",
            format!(
                "version {}, opens in apps from version {} on",
                summary.format.current, summary.format.minimum
            ),
        ),
        ("In use now", if is_open { "yes" } else { "no" }.to_owned()),
    ]
}

fn apps(visits: &[AppVisit]) -> String {
    if visits.is_empty() {
        return String::new();
    }
    let rows: Vec<(&str, String)> = visits
        .iter()
        .map(|visit| {
            let opens = if visit.can_open {
                "can open it"
            } else {
                "needs an update"
            };
            (
                visit.app.as_str(),
                format!(
                    "{opens}, last used on {}",
                    format_day(visit.seen_at).unwrap_or_default()
                ),
            )
        })
        .collect();
    format!("\n\nApps\n{}", table(&rows))
}

fn app_to_json(visit: &AppVisit) -> serde_json::Value {
    json!({
        "name": visit.app,
        "format": visit.format,
        "can_open": visit.can_open,
        "last_seen": format_day(visit.seen_at).unwrap_or_default(),
    })
}
