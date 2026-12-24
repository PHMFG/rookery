mod comments;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use comments::comments;

const IGNORED_FOLDERS: [&str; 3] = ["target", "third-party", ".git"];

pub type Checked<T> = Result<T, Box<dyn Error>>;

pub fn project_root() -> Checked<PathBuf> {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .as_ref()
        .and_then(|xtask| Path::new(xtask).parent())
        .map(Path::to_path_buf)
        .ok_or_else(|| "run it with cargo xtask, which says what folder it is in".into())
}

pub fn verify(root: &Path) -> Checked<()> {
    announce(root)?;
    reject_comments(root)?;
    lint_and_test(root)
}

pub fn announce(root: &Path) -> Checked<()> {
    let commit = git(root, &["log", "-1", "--format=%h %s"])?;
    let pending = if git(root, &["status", "--short"])?.is_empty() {
        ""
    } else {
        "\nwith changes outside the commit"
    };
    println!("Verifying {}\n{commit}{pending}", root.display());
    Ok(())
}

pub fn lint_and_test(root: &Path) -> Checked<()> {
    cargo(root, &["fmt", "--all", "--check"])?;
    cargo(
        root,
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    cargo(root, &["test", "--workspace"])
}

pub fn cargo(root: &Path, arguments: &[&str]) -> Checked<()> {
    println!("cargo {}", arguments.join(" "));
    let status = Command::new("cargo")
        .args(arguments)
        .current_dir(root)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("failed: cargo {}", arguments.join(" ")).into())
    }
}

pub fn reject_comments(root: &Path) -> Checked<()> {
    let mut total = 0;
    for file in rust_files(root)? {
        for comment in comments(&fs::read_to_string(&file)?) {
            total += 1;
            eprintln!("{}:{}: {}", file.display(), comment.line, comment.text);
        }
    }
    if total == 0 {
        Ok(())
    } else {
        Err(format!("{total} comment(s) in the code").into())
    }
}

pub fn rust_files(folder: &Path) -> Checked<Vec<PathBuf>> {
    let mut files = Vec::new();
    add_rust_files(folder, &mut files)?;
    Ok(files)
}

fn add_rust_files(folder: &Path, files: &mut Vec<PathBuf>) -> Checked<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if entry.file_type()?.is_dir() {
            if !IGNORED_FOLDERS.iter().any(|ignored| name == *ignored) {
                add_rust_files(&path, files)?;
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

fn git(root: &Path, arguments: &[&str]) -> Checked<String> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(root)
        .output()?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
