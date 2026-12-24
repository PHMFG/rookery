use std::path::PathBuf;
use std::thread;

use rookery_report::{AppIdentity, catch_panic, install, read_reports};

#[test]
fn crash_becomes_a_report_without_user_text_and_protected_section_does_not() {
    let folder = tempfile::tempdir().unwrap();
    let crashes: PathBuf = folder.path().join("quedas");
    let identity = AppIdentity {
        app: "galeria".into(),
        version: "0.1.0".into(),
    };
    install(identity, crashes.clone());
    assert_eq!(catch_panic(|| 7), Some(7));
    assert_eq!(
        catch_panic(|| -> u8 { unreachable!("imagem quebrada") }),
        None
    );
    assert!(read_reports(&crashes).is_empty());
    for secret in 0..12 {
        let crash = thread::spawn(move || {
            assert!(secret > 99, "abrindo carta-de-amor-{secret}.pdf");
        });
        assert!(crash.join().is_err());
    }
    let crash_reports = read_reports(&crashes);
    assert_eq!(crash_reports.len(), 10);
    let crash_report = &crash_reports[0];
    assert_eq!(
        (crash_report.app.as_str(), crash_report.version.as_str()),
        ("galeria", "0.1.0")
    );
    assert!(crash_report.file.ends_with("tests/crashes.rs"));
    assert!(crash_report.line > 0);
    assert!(
        crash_report
            .functions
            .iter()
            .any(|name| name.contains("crash_becomes_a_report"))
    );
    let contents = format!("{crash_reports:?}");
    assert!(!contents.contains("carta-de-amor") && !contents.contains("/Users/"));
}
