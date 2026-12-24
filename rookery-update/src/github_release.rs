use semver::Version;
use serde::Deserialize;

use crate::manifest::{MANIFEST_NAME, SIGNATURE_NAME};

#[derive(Deserialize)]
pub(crate) struct GithubRelease {
    #[serde(rename = "tag_name")]
    tag: String,
    #[serde(rename = "draft")]
    draft: bool,
    #[serde(rename = "prerelease")]
    prerelease: bool,
    #[serde(rename = "assets")]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    #[serde(rename = "name")]
    name: String,
    #[serde(rename = "browser_download_url")]
    url: String,
}

pub(crate) struct Candidate {
    pub version: Version,
    pub manifest: String,
    pub signature: String,
    assets: Vec<Asset>,
}

impl Candidate {
    fn from_github_release(github_release: GithubRelease) -> Option<Self> {
        if github_release.draft || github_release.prerelease {
            return None;
        }
        let version = version_from_tag(&github_release.tag)?;
        let manifest = url(&github_release.assets, MANIFEST_NAME)?.to_owned();
        let signature = url(&github_release.assets, SIGNATURE_NAME)?.to_owned();
        Some(Self {
            version,
            manifest,
            signature,
            assets: github_release.assets,
        })
    }

    pub fn url(&self, name: &str) -> Option<&str> {
        url(&self.assets, name)
    }
}

pub(crate) fn newest(releases: Vec<GithubRelease>, current: &Version) -> Option<Candidate> {
    releases
        .into_iter()
        .filter_map(Candidate::from_github_release)
        .filter(|candidate| candidate.version.cmp_precedence(current).is_gt())
        .max_by(|one, other| one.version.cmp_precedence(&other.version))
}

fn version_from_tag(tag: &str) -> Option<Version> {
    let number = tag.strip_prefix('v').unwrap_or(tag);
    Version::parse(number)
        .ok()
        .filter(|version| version.pre.is_empty())
}

fn url<'a>(assets: &'a [Asset], name: &str) -> Option<&'a str> {
    assets
        .iter()
        .find(|asset| asset.name == name)
        .map(|asset| asset.url.as_str())
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::{Asset, GithubRelease, newest};
    use crate::manifest::{MANIFEST_NAME, SIGNATURE_NAME};

    fn complete_release(tag: &str) -> GithubRelease {
        GithubRelease {
            tag: tag.to_owned(),
            draft: false,
            prerelease: false,
            assets: [MANIFEST_NAME, SIGNATURE_NAME]
                .map(|name| Asset {
                    name: name.to_owned(),
                    url: format!("/{name}"),
                })
                .into(),
        }
    }

    fn chosen(releases: Vec<GithubRelease>, current: &str) -> Option<String> {
        let current = Version::parse(current).expect("a versão do teste é válida");
        newest(releases, &current).map(|candidate| candidate.version.to_string())
    }

    #[test]
    fn the_highest_version_beats_the_last_published() {
        let published = ["v0.4.10", "v0.5.0", "v0.4.9"].map(complete_release).into();
        assert_eq!(chosen(published, "0.4.9").as_deref(), Some("0.5.0"));
    }

    #[test]
    fn ten_is_greater_than_nine() {
        let published = ["v0.4.9", "v0.4.10"].map(complete_release).into();
        assert_eq!(chosen(published, "0.4.9").as_deref(), Some("0.4.10"));
    }

    #[test]
    fn the_same_version_with_another_build_number_is_not_new() {
        assert_eq!(chosen(vec![complete_release("v1.0.0+2")], "1.0.0+1"), None);
    }

    #[test]
    fn the_final_version_is_offered_to_prerelease_users() {
        let published = vec![complete_release("v1.0.0")];
        assert_eq!(chosen(published, "1.0.0-teste.3").as_deref(), Some("1.0.0"));
    }

    #[test]
    fn drafts_and_prereleases_are_left_out() {
        let draft = GithubRelease {
            draft: true,
            ..complete_release("v2.0.0")
        };
        let test = GithubRelease {
            prerelease: true,
            ..complete_release("v2.0.0")
        };
        let prerelease_by_number_only = complete_release("v2.0.0-beta.1");
        assert_eq!(
            chosen(vec![draft, test, prerelease_by_number_only], "1.0.0"),
            None
        );
    }

    #[test]
    fn a_release_still_without_its_files_does_not_hide_the_previous_one() {
        let incomplete = GithubRelease {
            assets: Vec::new(),
            ..complete_release("v3.0.0")
        };
        let published = vec![
            incomplete,
            complete_release("v2.0.0"),
            complete_release("semana-boa"),
        ];
        assert_eq!(chosen(published, "1.0.0").as_deref(), Some("2.0.0"));
    }
}
