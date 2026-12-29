use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Failure;
use crate::probe::FINISHED;

const IN_WINDOW: &str = "ROOKERY_MEASURE_IN_WINDOW";

pub(crate) fn is_in_window() -> bool {
    std::env::var_os(IN_WINDOW).is_some()
}

pub(crate) fn open_and_wait(name: &str) -> Result<(), Failure> {
    let name = simplified(name);
    let folder = std::env::temp_dir().join("rookery-measure").join(&name);
    let app = package(&folder, &name, &std::env::current_exe()?)?;
    let (report, errors) = (folder.join("report.txt"), folder.join("errors.txt"));
    fs::write(&report, "")?;
    fs::write(&errors, "")?;
    let folder_of_the_system = format!("TMPDIR={}", std::env::temp_dir().display());
    let opened = run(Command::new("open")
        .args(["-W", "-n", "--env", &format!("{IN_WINDOW}=1")])
        .args(["--env", &folder_of_the_system])
        .arg("--stdout")
        .arg(&report)
        .arg("--stderr")
        .arg(&errors)
        .arg(app)
        .arg("--args")
        .args(std::env::args_os().skip(1)));
    eprint!("{}", fs::read_to_string(&errors)?);
    let report = fs::read_to_string(&report)?;
    print!("{report}");
    opened?;
    if is_finished(&report) {
        Ok(())
    } else {
        Err(Failure::Unfinished)
    }
}

fn simplified(name: &str) -> String {
    let is_simple = |letter: char| letter.is_ascii_alphanumeric();
    name.replace(|letter| !is_simple(letter), "-")
}

fn is_finished(report: &str) -> bool {
    let last = report.lines().last();
    last.is_some_and(|line| line.starts_with(FINISHED))
}

fn package(folder: &Path, name: &str, program: &Path) -> Result<PathBuf, Failure> {
    let app = folder.join(format!("{name}.app"));
    let contents = app.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::copy(program, contents.join("MacOS").join(name))?;
    fs::write(contents.join("Info.plist"), properties(name))?;
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(&app))?;
    Ok(app)
}

fn run(command: &mut Command) -> Result<(), Failure> {
    if command.status()?.success() {
        Ok(())
    } else {
        Err(Failure::Refused(
            command.get_program().to_string_lossy().into_owned(),
        ))
    }
}

fn properties(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>rookery.measure.{name}</string>
	<key>CFBundleName</key>
	<string>{name}</string>
	<key>CFBundleExecutable</key>
	<string>{name}</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>LSEnvironment</key>
	<dict>
		<key>MallocSpaceEfficient</key>
		<string>1</string>
	</dict>
	<key>LSMinimumSystemVersion</key>
	<string>12.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_is_an_app_that_macos_accepts() {
        let folder = tempfile::tempdir().unwrap();
        let app = package(folder.path(), "album", Path::new("/bin/echo")).unwrap();
        run(Command::new("codesign").arg("--verify").arg(&app)).unwrap();
        run(Command::new("plutil")
            .arg("-lint")
            .arg("-s")
            .arg(app.join("Contents/Info.plist")))
        .unwrap();
        let program = app.join("Contents/MacOS/album");
        let answer = Command::new(program).arg("hello").output().unwrap();
        assert_eq!(answer.stdout, b"hello\n");
    }

    #[test]
    fn a_name_fits_in_a_path_and_in_the_properties() {
        assert_eq!(simplified("Album & Co./2"), "Album---Co--2");
        assert_eq!(simplified("album"), "album");
    }

    #[test]
    fn a_report_that_stops_in_the_middle_did_not_finish() {
        assert!(is_finished("open: 10 MB\nfinished in 12 s\n"));
        for report in ["", "open: 10 MB\n", "finished in 12 s\nNOT VALID\n"] {
            assert!(!is_finished(report), "{report}");
        }
    }

    #[test]
    fn a_program_that_fails_is_named() {
        let failure = run(&mut Command::new("false")).unwrap_err();
        assert_eq!(failure.to_string(), "the program false failed");
    }
}
