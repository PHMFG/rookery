use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use minisign_verify::PublicKey;
use semver::Version;

use crate::address::Address;
use crate::download::{self, report_stage};
use crate::github_release::{Candidate, GithubRelease, newest};
use crate::identity::{Identity, Seal, identifier, require_same_app};
use crate::manifest::Manifest;
use crate::network::Network;
use crate::state::State;
use crate::workshop::{self, Workshop};
use crate::{Error, Ready, Release, UpdateStage, archive, swap};

const MAX_LIST_SIZE: u64 = 16 * 1024 * 1024;
const MAX_MANIFEST_SIZE: u64 = 256 * 1024;
const MAX_SIGNATURE_SIZE: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct UpdateSettings<'a> {
    pub url: &'a str,
    pub version: &'a str,
    pub key: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    OnLaunch,
    Scheduled,
}

#[derive(Clone, Debug)]
pub enum UpdateCheck {
    New(Box<Release>),
    UpToDate,
    Postponed,
    TooSoon,
    NoResponse,
}

#[derive(Clone, Debug)]
pub struct Updater {
    app: PathBuf,
    version: Version,
    key: PublicKey,
    address: Address,
    network: Network,
    state: State,
}

impl Updater {
    pub fn new(settings: &UpdateSettings<'_>, state: impl Into<PathBuf>) -> Result<Self, Error> {
        let program = std::env::current_exe().map_err(|_| Error::NotInsideApp)?;
        let app = program
            .ancestors()
            .find(|folder| {
                folder
                    .extension()
                    .is_some_and(|extension| extension == "app")
            })
            .ok_or(Error::NotInsideApp)?;
        Self::for_app(app, settings, state)
    }

    pub fn for_app(
        app: &Path,
        settings: &UpdateSettings<'_>,
        state: impl Into<PathBuf>,
    ) -> Result<Self, Error> {
        let address = Address::parse(settings.url)?;
        Ok(Self {
            app: app.canonicalize().map_err(Error::file(app))?,
            version: Version::parse(settings.version)
                .map_err(|_| Error::InvalidVersion(settings.version.to_owned()))?,
            key: PublicKey::from_base64(settings.key.trim()).map_err(|_| Error::InvalidKey)?,
            network: Network::new(&address),
            address,
            state: State::new(state.into()),
        })
    }

    pub fn find(&self, trigger: Trigger, now: SystemTime) -> Result<UpdateCheck, Error> {
        if self.state.is_postponed(now) {
            return Ok(UpdateCheck::Postponed);
        }
        if trigger == Trigger::Scheduled && !self.state.is_due(now) {
            return Ok(UpdateCheck::TooSoon);
        }
        let found = match self.query_releases() {
            Err(Error::NoResponse(_)) => return Ok(UpdateCheck::NoResponse),
            found => found?,
        };
        self.state.record_check(now)?;
        Ok(found.map_or(UpdateCheck::UpToDate, |release| {
            UpdateCheck::New(Box::new(release))
        }))
    }

    pub fn postpone(&self, now: SystemTime) -> Result<(), Error> {
        self.state.postpone(now)
    }

    pub fn download(
        &self,
        release: &Release,
        mut on_progress: impl FnMut(UpdateStage) -> ControlFlow<()>,
    ) -> Result<Ready, Error> {
        let workshop = Workshop::set_up(&self.app, &self.state)?;
        match self.prepare(release, &workshop, &mut on_progress) {
            Ok(new_app) => Ok(Ready {
                app: self.app.clone(),
                new_app,
                state: self.state.clone(),
                workshop,
            }),
            Err(cause) => {
                workshop.tear_down().ok();
                Err(cause)
            }
        }
    }

    pub fn remove_leftovers(&self) -> Result<(), Error> {
        workshop::clean_up(&self.app, &self.state)
    }

    pub fn take_message(&self) -> Result<Option<String>, Error> {
        self.state.take_message()
    }

    fn query_releases(&self) -> Result<Option<Release>, Error> {
        let list = self
            .network
            .fetch(&self.address.releases_url(), MAX_LIST_SIZE)?;
        let releases: Vec<GithubRelease> = serde_json::from_slice(&list)
            .map_err(|cause| Error::UnreadableManifest(cause.to_string()))?;
        newest(releases, &self.version)
            .map(|candidate| self.verify(&candidate))
            .transpose()
    }

    fn verify(&self, candidate: &Candidate) -> Result<Release, Error> {
        let data = self.fetch_file(&candidate.manifest, MAX_MANIFEST_SIZE)?;
        let signature = self.fetch_file(&candidate.signature, MAX_SIGNATURE_SIZE)?;
        let release = Manifest::verify(&data, &signature, &self.key)?.into_release(candidate)?;
        self.reject_other_server(&release.url)?;
        require_same_app(&identifier(&self.app)?, &release.identity.identifier)?;
        Ok(release)
    }

    fn fetch_file(&self, url: &str, limit: u64) -> Result<Vec<u8>, Error> {
        self.reject_other_server(url)?;
        self.network.fetch(url, limit)
    }

    fn reject_other_server(&self, url: &str) -> Result<(), Error> {
        if self.address.accepts(url) {
            Ok(())
        } else {
            Err(Error::UnreadableManifest(format!(
                "{url} fica em outro servidor"
            )))
        }
    }

    fn prepare(
        &self,
        release: &Release,
        workshop: &Workshop,
        on_progress: &mut impl FnMut(UpdateStage) -> ControlFlow<()>,
    ) -> Result<PathBuf, Error> {
        download::download(&self.network, release, &workshop.archive(), on_progress)?;
        report_stage(on_progress, UpdateStage::Extracting)?;
        let new_app = archive::extract(&workshop.archive(), &workshop.extracted())?;
        report_stage(on_progress, UpdateStage::Verifying)?;
        release
            .identity
            .require_match(&Identity::of_app(&new_app)?)?;
        require_same_app(&identifier(&self.app)?, &release.identity.identifier)?;
        Seal::of_app(&self.app)?.require(&new_app)?;
        report_stage(on_progress, UpdateStage::Installing)?;
        swap::persist(&new_app)?;
        Ok(new_app)
    }
}
