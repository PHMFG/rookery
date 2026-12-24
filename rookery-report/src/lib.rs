#![doc = include_str!("../../docs/public/report.md")]

mod crash_report;
mod hook;

pub use crash_report::{AppIdentity, CrashReport, read_reports, user_folder};
pub use hook::{catch_panic, install};
