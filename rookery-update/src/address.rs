use crate::Error;

const GITHUB: &str = "https://github.com/";
const THIS_MAC: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Address {
    GitHub { owner: String, project: String },
    ThisMac { base: String },
}

impl Address {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let trimmed = text.trim().trim_end_matches('/');
        parse_github(trimmed)
            .or_else(|| parse_this_mac(trimmed))
            .ok_or_else(|| Error::InvalidUrl(text.to_owned()))
    }

    pub fn releases_url(&self) -> String {
        match self {
            Self::GitHub { owner, project } => {
                format!("https://api.github.com/repos/{owner}/{project}/releases?per_page=100")
            }
            Self::ThisMac { base } => format!("{base}/releases"),
        }
    }

    pub fn accepts(&self, url: &str) -> bool {
        match self {
            Self::GitHub { .. } => url.starts_with(GITHUB),
            Self::ThisMac { base } => url
                .strip_prefix(base.as_str())
                .is_some_and(|rest| rest.starts_with('/')),
        }
    }
}

fn parse_github(text: &str) -> Option<Address> {
    let (owner, project) = text.strip_prefix(GITHUB)?.split_once('/')?;
    let project = project.strip_suffix(".git").unwrap_or(project);
    (is_plain_name(owner) && is_plain_name(project)).then(|| Address::GitHub {
        owner: owner.to_owned(),
        project: project.to_owned(),
    })
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | '.'))
}

fn parse_this_mac(text: &str) -> Option<Address> {
    let server = text.strip_prefix("http://")?.split('/').next()?;
    let (host, port) = server.rsplit_once(':')?;
    let is_valid_port = port.parse::<u16>().is_ok();
    (THIS_MAC.contains(&host) && is_valid_port).then(|| Address::ThisMac {
        base: text.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn a_github_repository_becomes_the_releases_url() {
        for text in [
            "https://github.com/dono/projeto",
            "https://github.com/dono/projeto/",
            "https://github.com/dono/projeto.git",
        ] {
            assert_eq!(
                Address::parse(text).unwrap().releases_url(),
                "https://api.github.com/repos/dono/projeto/releases?per_page=100"
            );
        }
    }

    #[test]
    fn an_unencrypted_url_only_works_for_this_mac() {
        assert!(Address::parse("http://127.0.0.1:8080").is_ok());
        for text in [
            "",
            "dono/projeto",
            "http://github.com/dono/projeto",
            "http://exemplo.com:80",
            "http://127.0.0.1:80@exemplo.com",
            "http://127.0.0.1.exemplo.com:80",
            "https://exemplo.com/dono/projeto",
            "https://github.com/dono",
            "https://github.com/dono/projeto/releases",
            "https://github.com/../projeto",
            "https://github.com/dono/projeto?x=1",
        ] {
            assert!(Address::parse(text).is_err(), "aceitou {text}");
        }
    }

    #[test]
    fn a_file_published_somewhere_else_is_rejected() {
        let github = Address::parse("https://github.com/dono/projeto").unwrap();
        assert!(github.accepts("https://github.com/dono/projeto/releases/download/v1/a.zip"));
        assert!(!github.accepts("https://github.com.exemplo.com/a.zip"));
        assert!(!github.accepts("http://github.com/dono/projeto/a.zip"));
        let local = Address::parse("http://127.0.0.1:80").unwrap();
        assert!(local.accepts("http://127.0.0.1:80/a.zip"));
        assert!(!local.accepts("http://127.0.0.1:8080/a.zip"));
    }
}
