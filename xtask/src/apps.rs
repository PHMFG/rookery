use std::fs;
use std::path::Path;
use std::process::Command;

use crate::{APPS, Resultado, raiz};

const REPOSITORY: &str = "https://github.com/PHMFG/rookery";
const GIT_LOCATION: [&str; 7] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_PREFIX",
    "GIT_OBJECT_DIRECTORY",
    "GIT_NAMESPACE",
];

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Passed,
    Failed,
    WithoutLibrary,
}

pub fn test_all() -> Resultado<()> {
    let mut broken = Vec::new();
    let mut tested = 0;
    for app in APPS {
        let folder = raiz().join("..").join(app);
        if !folder.join("Cargo.toml").exists() {
            return Err(format!("{app} is not next to the rookery folder").into());
        }
        println!("testing {app} with the rookery of this folder");
        match test_app(&folder, REPOSITORY, &raiz())? {
            Outcome::Passed => tested += 1,
            Outcome::Failed => broken.push(app),
            Outcome::WithoutLibrary => println!("{app} does not use rookery: nothing was tested"),
        }
    }
    if !broken.is_empty() {
        return Err(format!("this change breaks: {}", broken.join(", ")).into());
    }
    if tested == 0 {
        return Err("no app uses rookery: nothing was tested".into());
    }
    Ok(())
}

fn test_app(app: &Path, repository: &str, library: &Path) -> Resultado<Outcome> {
    let lock = app.join("Cargo.lock");
    let original = fs::read_to_string(&lock)?;
    let published = packages_from(repository, &original);
    if published.is_empty() {
        return Ok(Outcome::WithoutLibrary);
    }
    let tested = test_swapped(app, repository, library, &published);
    fs::write(&lock, original)?;
    tested
}

fn test_swapped(
    app: &Path,
    repository: &str,
    library: &Path,
    published: &[String],
) -> Resultado<Outcome> {
    let swaps = swaps(repository, library, published)?;
    let cargo = |arguments: &[&str]| {
        let mut cargo = Command::new("cargo");
        cargo.current_dir(app).args(arguments).args(&swaps);
        forget_the_calling_repository(&mut cargo);
        cargo
    };
    if !cargo(&["update"]).args(published).status()?.success() {
        return Err(format!("cargo could not swap rookery in {}", app.display()).into());
    }
    let kept = packages_from(repository, &fs::read_to_string(app.join("Cargo.lock"))?);
    if !kept.is_empty() {
        return Err(format!(
            "{} would be tested with the published version of: {}",
            app.display(),
            kept.join(", ")
        )
        .into());
    }
    let passed = cargo(&["test", "--workspace", "--locked"])
        .status()?
        .success();
    Ok(if passed {
        Outcome::Passed
    } else {
        Outcome::Failed
    })
}

fn forget_the_calling_repository(command: &mut Command) {
    for variable in GIT_LOCATION {
        command.env_remove(variable);
    }
}

fn swaps(repository: &str, library: &Path, published: &[String]) -> Resultado<Vec<String>> {
    let mut swaps = Vec::new();
    for package in published {
        let folder = library.join(package);
        if folder.join("Cargo.toml").exists() {
            swaps.push("--config".to_owned());
            swaps.push(format!(
                "patch.'{repository}'.{package}.path='{}'",
                folder.canonicalize()?.display()
            ));
        }
    }
    Ok(swaps)
}

fn packages_from(repository: &str, lock: &str) -> Vec<String> {
    lock.split("[[package]]")
        .filter(|package| {
            value_of("source", package)
                .and_then(|source| source.strip_prefix("git+")?.strip_prefix(repository))
                .is_some_and(|rest| rest.starts_with(['?', '#']))
        })
        .filter_map(|package| value_of("name", package))
        .map(str::to_owned)
        .collect()
}

fn value_of<'a>(key: &str, package: &'a str) -> Option<&'a str> {
    package
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(" = "))
        .map(|value| value.trim_matches('"'))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct Workshop {
        folder: tempfile::TempDir,
    }

    impl Workshop {
        fn new() -> Self {
            Self {
                folder: tempfile::tempdir().expect("temporary folder"),
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.folder.path().join(name)
        }

        fn package(&self, folder: &str, name: &str, version: &str, dependencies: &str, code: &str) {
            let folder = self.path(folder);
            fs::create_dir_all(folder.join("src")).expect("package folder");
            fs::write(
                folder.join("Cargo.toml"),
                format!(
                    "[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2024\"\n\n[dependencies]\n{dependencies}\n[workspace]\n"
                ),
            )
            .expect("manifest");
            fs::write(folder.join("src/lib.rs"), code).expect("code");
        }

        fn library(&self, folder: &str, version: &str, answer: u8) {
            self.package(
                folder,
                "rookery",
                version,
                "",
                &format!("pub fn answer() -> u8 {{ {answer} }}\n"),
            );
        }

        fn published(&self) -> String {
            self.library("published", "0.1.0", 1);
            for arguments in [
                &["init", "--quiet"][..],
                &["add", "."],
                &[
                    "-c",
                    "user.name=test",
                    "-c",
                    "user.email=test@example.com",
                    "commit",
                    "--quiet",
                    "--message=first",
                ],
            ] {
                run("git", arguments, &self.path("published"));
            }
            format!("file://{}", self.path("published").display())
        }

        fn app(&self, dependency: &str, expected: u8) -> PathBuf {
            self.package(
                "app",
                "app",
                "0.1.0",
                dependency,
                &format!(
                    "#[test]\nfn answers() {{ assert_eq!(rookery::answer(), {expected}); }}\n"
                ),
            );
            run("cargo", &["generate-lockfile"], &self.path("app"));
            self.path("app")
        }
    }

    fn run(program: &str, arguments: &[&str], folder: &Path) {
        let mut command = Command::new(program);
        command.args(arguments).current_dir(folder);
        forget_the_calling_repository(&mut command);
        let status = command.status().expect("the program starts");
        assert!(status.success(), "{program} {arguments:?}");
    }

    #[test]
    fn app_is_tested_with_this_folder_even_when_the_version_changed() {
        let workshop = Workshop::new();
        let repository = workshop.published();
        workshop.library("here/rookery", "0.2.0", 2);
        let app = workshop.app(&format!("rookery = {{ git = \"{repository}\" }}\n"), 2);
        let before = fs::read(app.join("Cargo.lock")).expect("lock");

        let outcome = test_app(&app, &repository, &workshop.path("here")).expect("the test runs");

        assert_eq!(outcome, Outcome::Passed);
        assert_eq!(fs::read(app.join("Cargo.lock")).expect("lock"), before);
    }

    #[test]
    fn app_broken_by_this_folder_fails() {
        let workshop = Workshop::new();
        let repository = workshop.published();
        workshop.library("here/rookery", "0.2.0", 2);
        let app = workshop.app(&format!("rookery = {{ git = \"{repository}\" }}\n"), 1);

        let outcome = test_app(&app, &repository, &workshop.path("here")).expect("the test runs");

        assert_eq!(outcome, Outcome::Failed);
    }

    #[test]
    fn swap_that_does_not_hold_is_an_error_with_the_name() {
        let workshop = Workshop::new();
        let repository = workshop.published();
        let app = workshop.app(&format!("rookery = {{ git = \"{repository}\" }}\n"), 1);
        let before = fs::read(app.join("Cargo.lock")).expect("lock");

        let error = test_app(&app, &repository, &workshop.path("here"))
            .expect_err("the published version would be tested");

        assert!(error.to_string().ends_with("published version of: rookery"));
        assert_eq!(fs::read(app.join("Cargo.lock")).expect("lock"), before);
    }

    #[test]
    fn app_without_the_library_is_not_counted_as_approved() {
        let workshop = Workshop::new();
        workshop.package("app", "app", "0.1.0", "", "");
        run("cargo", &["generate-lockfile"], &workshop.path("app"));

        let outcome = test_app(&workshop.path("app"), REPOSITORY, workshop.folder.path())
            .expect("nothing to run");

        assert_eq!(outcome, Outcome::WithoutLibrary);
    }

    #[test]
    fn packages_are_found_by_the_repository_they_come_from() {
        let lock = "version = 4\n\n[[package]]\nname = \"rookery\"\nversion = \"0.1.1\"\n\
                    source = \"git+https://github.com/PHMFG/rookery?tag=v0.1.1#1a2b\"\n\n\
                    [[package]]\nname = \"rookery-of-someone-else\"\nversion = \"1.0.0\"\n\
                    source = \"git+https://github.com/PHMFG/rookery-of-someone-else#1a2b\"\n\n\
                    [[package]]\nname = \"app\"\nversion = \"0.1.0\"\n";
        assert_eq!(packages_from(REPOSITORY, lock), ["rookery"]);
    }

    #[test]
    fn commands_do_not_reach_the_repository_that_called_them() {
        let mut command = Command::new("git");
        command.env("GIT_DIR", "/somewhere/.git");
        forget_the_calling_repository(&mut command);
        let given: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_some())
            .collect();
        assert!(given.is_empty());
    }
}
