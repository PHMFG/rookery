mod ai;
mod apps;
mod documentation;
mod guides;
mod reference;
mod signing;
mod site;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use workspace_checks::{
    Checked as TaskResult, announce, lint_and_test, reject_comments, rust_files,
};

const APPS: [&str; 2] = ["magpie", "weaver"];
const PACKAGE_WITH_UNSAFE: &str = "rookery-macos";
const SHARED_LINTS: &str = "[lints]\nworkspace = true";
const CRASHES: &str = "1000";

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    let arguments: Vec<String> = std::env::args().skip(2).collect();
    let result = match command.as_str() {
        "comentarios" => reject_comments(&root()),
        "documentacao" => documentation::require(),
        "ia" => ai::generate(),
        "site" => site::build(),
        "verificar" => verify(),
        "testar-apps" => apps::test_all(),
        "medir" => measure(),
        "quedas" => force_crashes(),
        "chave" => signing::create_key(&arguments),
        "assinar" => signing::sign(&arguments),
        _ => Err(
            "use: cargo xtask verificar | comentarios | documentacao | ia | site | testar-apps | medir | quedas | chave | assinar"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn verify() -> TaskResult<()> {
    announce(&root())?;
    reject_comments(&root())?;
    reject_app_names()?;
    reject_misplaced_unsafe()?;
    documentation::require()?;
    ai::require()?;
    site::require()?;
    cargo(&[
        "clippy",
        "--package",
        "rookery-indexer",
        "--no-default-features",
        "--",
        "-D",
        "warnings",
    ])?;
    lint_and_test(&root())
}

fn force_crashes() -> TaskResult<()> {
    run(Command::new(env!("CARGO"))
        .current_dir(root())
        .env("ROOKERY_QUEDAS", CRASHES)
        .args(["test", "--release", "--package", "rookery-store"])
        .args(["--test", "crash", "--", "--nocapture"]))
}

fn measure() -> TaskResult<()> {
    cargo(&["build", "--release", "--package", "galeria"])?;
    let program = root().join("target/release/galeria");
    let workshop = std::env::temp_dir().join("rookery-galeria");
    let library = workshop.join("biblioteca");
    fs::create_dir_all(&workshop)?;
    run(Command::new(&program)
        .arg("--so-criar")
        .arg("--pasta")
        .arg(&library))?;
    let app = bundle(&workshop, &program)?;
    let report = workshop.join("medicao.txt");
    fs::write(&report, "")?;
    run(Command::new("open")
        .args(["-W", "-n", "--stdout"])
        .arg(&report)
        .arg(&app)
        .args(["--args", "--medir", "--pasta"])
        .arg(&library))?;
    print!("{}", fs::read_to_string(&report)?);
    Ok(())
}

fn bundle(workshop: &Path, program: &Path) -> TaskResult<PathBuf> {
    let app = workshop.join("galeria.app");
    let contents = app.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::copy(program, contents.join("MacOS/galeria"))?;
    fs::copy(
        root().join("galeria/Info.plist"),
        contents.join("Info.plist"),
    )?;
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(&app))?;
    Ok(app)
}

fn run(command: &mut Command) -> TaskResult<()> {
    if command.status()?.success() {
        Ok(())
    } else {
        Err(format!("falhou: {command:?}").into())
    }
}

fn cargo(arguments: &[&str]) -> TaskResult<()> {
    workspace_checks::cargo(&root(), arguments)
}

fn root() -> PathBuf {
    workspace_checks::project_root()
        .expect("o xtask roda por `cargo xtask`, que diz em que pasta ele está")
}

fn reject_app_names() -> TaskResult<()> {
    let mut problems = Vec::new();
    for entry in fs::read_dir(root())? {
        let package = entry?;
        if !package.file_name().to_string_lossy().starts_with("rookery") {
            continue;
        }
        for file in rust_files(&package.path())? {
            let code = fs::read_to_string(&file)?;
            problems.extend(
                lines_naming_an_app(&code)
                    .into_iter()
                    .map(|line| format!("{}:{line}: cita um app", file.display())),
            );
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n").into())
    }
}

fn reject_misplaced_unsafe() -> TaskResult<()> {
    let mut problems = Vec::new();
    for entry in fs::read_dir(root())? {
        let package = entry?;
        let Ok(manifest) = fs::read_to_string(package.path().join("Cargo.toml")) else {
            continue;
        };
        let name = package.file_name().to_string_lossy().into_owned();
        if name != PACKAGE_WITH_UNSAFE && !manifest.contains(SHARED_LINTS) {
            problems.push(format!(
                "{name}: falta seguir as regras de todos, que proíbem unsafe"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n").into())
    }
}

fn lines_naming_an_app(code: &str) -> Vec<usize> {
    code.lines()
        .enumerate()
        .filter(|(_, line)| {
            let line = line.to_lowercase();
            APPS.iter().any(|app| line.contains(app))
        })
        .map(|(position, _)| position + 1)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::lines_naming_an_app;

    #[test]
    fn app_name_in_code_is_found() {
        let code = "fn a() {}\nconst B: &str = \"Magpie\";\nfn weaver() {}\n";
        assert_eq!(lines_naming_an_app(code), [2, 3]);
        assert!(lines_naming_an_app("fn galeria() {}").is_empty());
    }
}
