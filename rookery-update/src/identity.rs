use std::path::Path;
use std::process::{Command, Output};

use semver::Version;

use crate::Error;

const PLUTIL: &str = "/usr/bin/plutil";
const CODESIGN: &str = "/usr/bin/codesign";
const REQUIREMENT_NOT_MET: i32 = 3;

#[derive(Clone, Debug)]
pub(crate) struct Identity {
    pub identifier: String,
    pub version: Version,
}

impl Identity {
    pub fn of_app(app: &Path) -> Result<Self, Error> {
        let version = read_from_app(app, "CFBundleShortVersionString")?;
        Ok(Self {
            identifier: identifier(app)?,
            version: Version::parse(&version).map_err(|_| Error::InvalidVersion(version))?,
        })
    }

    pub fn require_match(&self, received: &Self) -> Result<(), Error> {
        require_same_app(&self.identifier, &received.identifier)?;
        if self.version == received.version {
            Ok(())
        } else {
            Err(Error::VersionMismatch {
                expected: self.version.clone(),
                received: received.version.clone(),
            })
        }
    }
}

pub(crate) fn require_same_app(expected: &str, received: &str) -> Result<(), Error> {
    if expected == received {
        Ok(())
    } else {
        Err(Error::DifferentApp {
            expected: expected.to_owned(),
            received: received.to_owned(),
        })
    }
}

pub(crate) fn identifier(app: &Path) -> Result<String, Error> {
    read_from_app(app, "CFBundleIdentifier")
}

fn read_from_app(app: &Path, field: &str) -> Result<String, Error> {
    let output = run(
        Command::new(PLUTIL)
            .args(["-extract", field, "raw", "-o", "-"])
            .arg(app.join("Contents/Info.plist")),
        "plutil",
    )?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(Error::InvalidPackage(format!(
            "o Info.plist não tem {field}"
        )))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Seal {
    Unsigned,
    Local,
    Team(String),
}

impl Seal {
    pub fn of_app(app: &Path) -> Result<Self, Error> {
        let output = run(
            Command::new(CODESIGN)
                .args(["--display", "--verbose=2"])
                .arg(app),
            "codesign",
        )?;
        let text = String::from_utf8_lossy(&output.stderr);
        if output.status.success() {
            Ok(Self::parse(&text))
        } else if text.contains("not signed at all") {
            Ok(Self::Unsigned)
        } else {
            Err(Error::Program {
                name: "codesign",
                cause: text.trim().to_owned(),
            })
        }
    }

    fn parse(text: &str) -> Self {
        let team = text
            .lines()
            .find_map(|line| line.strip_prefix("TeamIdentifier="))
            .filter(|team| team.chars().all(|letter| letter.is_ascii_alphanumeric()));
        match team {
            Some(team) => Self::Team(team.to_owned()),
            None if text.contains("linker-signed") => Self::Unsigned,
            None => Self::Local,
        }
    }

    pub fn require(&self, new_app: &Path) -> Result<(), Error> {
        let requirement = match self {
            Self::Unsigned => return Ok(()),
            Self::Local => None,
            Self::Team(team) => Some(format!(
                "-R=anchor apple generic and certificate leaf[subject.OU] = \"{team}\""
            )),
        };
        let output = run(
            Command::new(CODESIGN)
                .args(["--verify", "--deep", "--strict"])
                .args(requirement)
                .arg(new_app),
            "codesign",
        )?;
        match (output.status.code(), self) {
            (Some(0), _) => Ok(()),
            (Some(REQUIREMENT_NOT_MET), Self::Team(team)) => {
                Err(Error::DifferentDeveloper(team.clone()))
            }
            _ => {
                let cause = String::from_utf8_lossy(&output.stderr);
                Err(Error::BrokenSeal(cause.trim().to_owned()))
            }
        }
    }
}

fn run(command: &mut Command, name: &'static str) -> Result<Output, Error> {
    command.output().map_err(|cause| Error::Program {
        name,
        cause: cause.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::{CODESIGN, Seal};
    use crate::Error;

    #[test]
    fn an_app_from_another_team_is_rejected() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("programa");
        std::fs::copy("/usr/bin/true", &program).unwrap();
        let signed = Command::new(CODESIGN)
            .args(["--force", "--sign", "-"])
            .arg(&program)
            .output()
            .unwrap();
        assert!(signed.status.success());
        assert!(Seal::Local.require(&program).is_ok());
        let error = Seal::Team("ABCDE12345".to_owned())
            .require(&program)
            .unwrap_err();
        assert!(matches!(error, Error::DifferentDeveloper(team) if team == "ABCDE12345"));
    }

    #[test]
    fn the_team_is_read_from_the_codesign_description() {
        let text = "Identifier=com.exemplo.app\nAuthority=Apple Root CA\nTeamIdentifier=ABCDE12345\nSealed Resources version=2";
        assert_eq!(Seal::parse(text), Seal::Team("ABCDE12345".to_owned()));
    }

    #[test]
    fn a_signature_made_on_the_mac_itself_has_no_team() {
        let text = "flags=0x2(adhoc)\nSignature=adhoc\nTeamIdentifier=not set";
        assert_eq!(Seal::parse(text), Seal::Local);
    }

    #[test]
    fn a_seal_added_by_the_linker_does_not_protect_the_package() {
        let text = "flags=0x20002(adhoc,linker-signed)\nTeamIdentifier=not set";
        assert_eq!(Seal::parse(text), Seal::Unsigned);
    }

    #[test]
    fn a_team_id_cannot_inject_text_into_the_requirement() {
        let text = "TeamIdentifier=A\" or anchor apple or \"";
        assert_eq!(Seal::parse(text), Seal::Local);
    }
}
