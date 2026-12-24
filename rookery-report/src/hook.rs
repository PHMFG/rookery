use std::backtrace::Backtrace;
use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::crash_report::{AppIdentity, CrashReport, save};

const PATH_PARTS: usize = 3;
const KEPT_FUNCTIONS: usize = 60;

thread_local! {
    static PROTECTED: Cell<bool> = const { Cell::new(false) };
}

pub fn install(identity: AppIdentity, folder: PathBuf) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |crash| {
        if PROTECTED.get() {
            return;
        }
        let _ = save(&folder, &describe_crash(&identity, crash));
        previous(crash);
    }));
}

pub fn catch_panic<T>(action: impl FnOnce() -> T) -> Option<T> {
    let was_protected = PROTECTED.replace(true);
    let outcome = panic::catch_unwind(AssertUnwindSafe(action)).ok();
    PROTECTED.set(was_protected);
    outcome
}

fn describe_crash(identity: &AppIdentity, crash: &PanicHookInfo<'_>) -> CrashReport {
    let (file, line) = crash.location().map_or((String::new(), 0), |location| {
        (shorten(location.file()), location.line())
    });
    CrashReport {
        app: identity.app.clone(),
        version: identity.version.clone(),
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as i64),
        file,
        line,
        functions: functions(&Backtrace::force_capture().to_string()),
    }
}

fn shorten(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    parts[parts.len().saturating_sub(PATH_PARTS)..].join("/")
}

fn functions(backtrace: &str) -> Vec<String> {
    let names: Vec<String> = backtrace.lines().filter_map(function_name).collect();
    let start = names
        .iter()
        .rposition(|name| name.contains("panicking::") || name.contains("begin_unwind"))
        .map_or(0, |position| position + 1);
    names.into_iter().skip(start).take(KEPT_FUNCTIONS).collect()
}

fn function_name(line: &str) -> Option<String> {
    let (number, name) = line.trim_start().split_once(": ")?;
    number.parse::<u32>().ok()?;
    Some(name.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_from_the_build_machine_does_not_appear() {
        assert_eq!(
            shorten("/Users/alguem/projetos/rookery-ui/src/button.rs"),
            "rookery-ui/src/button.rs"
        );
        assert_eq!(shorten("src/button.rs"), "src/button.rs");
    }

    #[test]
    fn backtrace_becomes_only_names_from_the_crash_on() {
        let backtrace = "   0: std::backtrace::Backtrace::create\n             at /Users/alguem/a.rs:1\n   1: core::panicking::panic_fmt\n   2: app::abrir\n             at ./src/main.rs:9:5\n   3: app::main\n";
        assert_eq!(functions(backtrace), ["app::abrir", "app::main"]);
    }
}
