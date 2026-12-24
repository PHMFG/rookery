use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

const KEPT_REPORTS: usize = 10;
const NAME_SUFFIX: &str = ".json";

static CRASHES: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppIdentity {
    pub app: String,
    #[serde(rename = "versao")]
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashReport {
    pub app: String,
    #[serde(rename = "versao")]
    pub version: String,
    #[serde(rename = "em")]
    pub at: i64,
    #[serde(rename = "arquivo")]
    pub file: String,
    #[serde(rename = "linha")]
    pub line: u32,
    #[serde(rename = "funcoes")]
    pub functions: Vec<String>,
}

pub fn user_folder() -> Option<PathBuf> {
    env::home_dir().map(|home| home.join("Library/Application Support/Rookery/quedas"))
}

pub fn read_reports(folder: &Path) -> Vec<CrashReport> {
    let mut crash_reports: Vec<CrashReport> = files(folder)
        .iter()
        .filter_map(|path| fs::read(path).ok())
        .filter_map(|contents| serde_json::from_slice(&contents).ok())
        .collect();
    crash_reports.sort_by_key(|crash_report| std::cmp::Reverse(crash_report.at));
    crash_reports
}

pub(crate) fn save(folder: &Path, crash_report: &CrashReport) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let name = format!(
        "{:015}-{}-{:03}{NAME_SUFFIX}",
        crash_report.at,
        std::process::id(),
        CRASHES.fetch_add(1, Ordering::Relaxed)
    );
    fs::write(folder.join(name), serde_json::to_vec_pretty(crash_report)?)?;
    let mut old_files = files(folder);
    old_files.sort();
    let excess = old_files.len().saturating_sub(KEPT_REPORTS);
    old_files.iter().take(excess).try_for_each(fs::remove_file)
}

fn files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.to_string_lossy().ends_with(NAME_SUFFIX))
        .collect()
}
