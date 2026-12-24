use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use crate::Checked;

pub(crate) fn git(root: &Path, arguments: &[&str]) -> Checked<String> {
    let mut git = Command::new("git");
    git.args(arguments).current_dir(root);
    answer(git)
}

fn answer(mut git: Command) -> Checked<String> {
    forget_the_calling_repository(&mut git);
    let output = git.output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().into())
    }
}

pub fn forget_the_calling_repository(command: &mut Command) {
    let inherited = std::env::vars_os().map(|(name, _)| name);
    let given = command.get_envs().map(|(name, _)| name.to_owned());
    let names: Vec<OsString> = inherited
        .chain(given)
        .filter(|name| belongs_to_git(name))
        .collect();
    for name in names {
        command.env_remove(name);
    }
}

fn belongs_to_git(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b"GIT_")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn repository(folder: &Path, message: &str) {
        fs::create_dir(folder).expect("temporary folder");
        for arguments in [
            &["init", "--quiet"][..],
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "--quiet",
                "--allow-empty",
                "--message",
                message,
            ],
        ] {
            let made = Command::new("git")
                .args(arguments)
                .current_dir(folder)
                .env_clear()
                .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
                .status()
                .expect("git starts");
            assert!(made.success(), "{arguments:?}");
        }
    }

    #[test]
    fn git_answers_for_the_folder_and_not_for_the_repository_that_called() {
        let folder = tempfile::tempdir().expect("temporary folder");
        let (project, caller) = (folder.path().join("project"), folder.path().join("caller"));
        repository(&project, "of the project");
        repository(&caller, "of the caller");
        let mut command = Command::new("git");
        command
            .args(["log", "-1", "--format=%s"])
            .current_dir(&project)
            .env("GIT_DIR", caller.join(".git"))
            .env("GIT_INDEX_FILE", caller.join(".git/index"));

        assert_eq!(answer(command).expect("git answers"), "of the project");
    }

    #[test]
    fn only_the_variables_of_git_are_forgotten() {
        let mut command = Command::new("git");
        command.env("GIT_DIR", "/somewhere/.git").env("OTHER", "1");

        forget_the_calling_repository(&mut command);

        let kept: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_some())
            .map(|(name, _)| name)
            .collect();
        assert_eq!(kept, ["OTHER"]);
    }

    #[test]
    fn git_that_fails_is_an_error() {
        let folder = tempfile::tempdir().expect("temporary folder");
        assert!(git(folder.path(), &["log"]).is_err());
    }
}
