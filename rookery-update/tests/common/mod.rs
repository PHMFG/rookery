mod app;
mod server;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use minisign::{KeyAlgorithm, KeyPair};
use rookery_update::{
    MANIFEST_NAME, Release, SIGNATURE_NAME, Trigger, UpdateCheck, UpdateSettings, Updater,
    describe, package,
};
use serde_json::{Value, json};
use tempfile::TempDir;

pub use app::{IDENTIFIER, Snapshot, create_app, snapshot};
pub use server::{Response, Server};

pub const CURRENT_VERSION: &str = "1.0.0";
pub const NEW_VERSION: &str = "2.0.0";

pub struct Workbench {
    folder: TempDir,
    key: KeyPair,
    releases: Mutex<Vec<Value>>,
    pub server: Server,
}

pub struct ReleaseUpload {
    pub tag: String,
    pub file: String,
    pub package: Vec<u8>,
    pub manifest: Vec<u8>,
    pub signature: Vec<u8>,
    pub draft: bool,
    pub prerelease: bool,
}

impl Workbench {
    pub fn new() -> Self {
        let workbench = Self {
            folder: tempfile::tempdir().expect("the temporary folder opens"),
            key: key_pair(),
            releases: Mutex::default(),
            server: Server::start(),
        };
        create_app(&workbench.app(), IDENTIFIER, CURRENT_VERSION);
        workbench.serve_release_list();
        workbench
    }

    pub fn path(&self) -> PathBuf {
        self.folder
            .path()
            .canonicalize()
            .expect("the temporary folder exists")
    }

    pub fn app(&self) -> PathBuf {
        let folder = self.folder.path().join("Applications");
        fs::create_dir_all(&folder).expect("the applications folder is created");
        folder
            .canonicalize()
            .expect("the applications folder exists")
            .join("Example.app")
    }

    pub fn state_dir(&self) -> PathBuf {
        self.path().join("state")
    }

    pub fn public_key(&self) -> String {
        self.key.pk.to_base64()
    }

    pub fn updater(&self) -> Updater {
        self.updater_for(&self.app(), CURRENT_VERSION)
    }

    pub fn updater_for(&self, app: &Path, version: &str) -> Updater {
        let settings = UpdateSettings {
            url: &self.server.url(),
            version,
            key: &self.public_key(),
        };
        Updater::for_app(app, &settings, self.state_dir()).expect("the test settings are valid")
    }

    pub fn release(&self) -> Release {
        match self.updater().find(Trigger::OnLaunch, SystemTime::now()) {
            Ok(UpdateCheck::New(release)) => *release,
            other => unreachable!("the test published a new version, but got {other:?}"),
        }
    }

    pub fn build_app(&self, version: &str) -> PathBuf {
        let app = self.path().join("build").join(version).join("Example.app");
        create_app(&app, IDENTIFIER, version);
        app
    }

    pub fn build_reference_app(&self, version: &str) -> PathBuf {
        let app = self.path().join("reference").join(version);
        if !app.exists() {
            create_app(&app, IDENTIFIER, version);
        }
        app
    }

    pub fn upload(&self, app: &Path, version: &str) -> ReleaseUpload {
        let file = format!("Example-{version}.zip");
        let path = self.path().join(&file);
        fs::remove_file(&path).ok();
        package(app, &path).expect("the test app fits in a package");
        let manifest = describe(&path, "Fixed blank thumbnails.")
            .expect("the test package has a complete app")
            .into_bytes();
        ReleaseUpload {
            tag: format!("v{version}"),
            file,
            package: fs::read(&path).expect("the package was created"),
            signature: self.sign(&manifest),
            manifest,
            draft: false,
            prerelease: false,
        }
    }

    pub fn handmade_upload(
        &self,
        identifier: &str,
        version: &str,
        package: Vec<u8>,
    ) -> ReleaseUpload {
        let file = "Example.zip".to_owned();
        let manifest = json!({
            "identificador": identifier,
            "versao": version,
            "arquivo": file,
            "tamanho": package.len(),
            "impressao": blake3::hash(&package).to_string(),
            "novidades": "",
        })
        .to_string()
        .into_bytes();
        ReleaseUpload {
            tag: format!("v{version}"),
            file,
            package,
            signature: self.sign(&manifest),
            manifest,
            draft: false,
            prerelease: false,
        }
    }

    pub fn sign(&self, data: &[u8]) -> Vec<u8> {
        sign_with(&self.key, data)
    }

    pub fn publish(&self, upload: ReleaseUpload) -> String {
        let folder = format!("/download/{}", upload.tag);
        let files = [
            (MANIFEST_NAME, upload.manifest),
            (SIGNATURE_NAME, upload.signature),
            (&upload.file, upload.package),
        ];
        let mut published = Vec::new();
        for (name, data) in files {
            let path = format!("{folder}/{name}");
            let url = format!("{}{path}", self.server.url());
            published.push(json!({ "name": name, "browser_download_url": url }));
            self.server.set_response(&path, Response::Body(data));
        }
        self.releases.lock().expect("no test crashed").push(json!({
            "tag_name": upload.tag,
            "draft": upload.draft,
            "prerelease": upload.prerelease,
            "assets": published,
            "body": "text that was not signed",
        }));
        self.serve_release_list();
        format!("{folder}/{}", upload.file)
    }

    pub fn publish_version(&self, version: &str) -> String {
        let app = self.build_app(version);
        self.publish(self.upload(&app, version))
    }

    fn serve_release_list(&self) {
        let list = Value::from(self.releases.lock().expect("no test crashed").clone());
        let body = Response::Body(list.to_string().into_bytes());
        self.server.set_response("/releases", body);
    }
}

pub fn key_pair() -> KeyPair {
    KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("the key pair is generated")
}

pub fn sign_with(key: &KeyPair, data: &[u8]) -> Vec<u8> {
    minisign::sign(Some(&key.pk), &key.sk, data, None, None)
        .expect("the test key signs")
        .into_string()
        .into_bytes()
}

pub fn write_file(path: &Path, data: &[u8]) {
    let folder = path.parent().expect("the path has a folder");
    fs::create_dir_all(folder).expect("the test folder is created");
    fs::File::create(path)
        .and_then(|mut file| file.write_all(data))
        .expect("the test file is written");
}
