use blake3::Hash;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::github_release::Candidate;
use crate::identity::Identity;

pub const MANIFEST_NAME: &str = "atualizacao.json";
pub const SIGNATURE_NAME: &str = "atualizacao.json.minisig";

pub(crate) const MAX_PACKAGE_SIZE: u64 = 1024 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(crate) struct Manifest {
    #[serde(rename = "identificador")]
    pub identifier: String,
    #[serde(rename = "versao")]
    pub version: Version,
    #[serde(rename = "arquivo")]
    pub file: String,
    #[serde(rename = "tamanho")]
    pub size: u64,
    #[serde(rename = "impressao")]
    pub fingerprint: String,
    #[serde(rename = "novidades")]
    pub release_notes: String,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub(crate) identity: Identity,
    pub(crate) url: String,
    pub(crate) size: u64,
    pub(crate) fingerprint: Hash,
    release_notes: String,
}

impl Release {
    pub fn version(&self) -> String {
        self.identity.version.to_string()
    }

    pub fn release_notes(&self) -> &str {
        &self.release_notes
    }

    pub const fn size(&self) -> u64 {
        self.size
    }
}

impl Manifest {
    pub fn verify(data: &[u8], signature: &[u8], key: &PublicKey) -> Result<Self, Error> {
        let signature = std::str::from_utf8(signature)
            .ok()
            .and_then(|text| Signature::decode(text).ok())
            .ok_or(Error::InvalidSignature)?;
        key.verify(data, &signature, false)
            .map_err(|_| Error::InvalidSignature)?;
        serde_json::from_slice(data).map_err(|cause| Error::UnreadableManifest(cause.to_string()))
    }

    pub fn into_release(self, candidate: &Candidate) -> Result<Release, Error> {
        if self.version != candidate.version {
            return Err(Error::VersionMismatch {
                expected: candidate.version.clone(),
                received: self.version,
            });
        }
        if self.size > MAX_PACKAGE_SIZE {
            return Err(Error::ResponseTooLarge {
                limit: MAX_PACKAGE_SIZE,
            });
        }
        let fingerprint = Hash::from_hex(&self.fingerprint)
            .map_err(|cause| Error::UnreadableManifest(cause.to_string()))?;
        let url = candidate
            .url(&self.file)
            .ok_or_else(|| Error::UnreadableManifest(format!("falta o arquivo {}", self.file)))?;
        Ok(Release {
            url: url.to_owned(),
            identity: Identity {
                identifier: self.identifier,
                version: self.version,
            },
            size: self.size,
            fingerprint,
            release_notes: self.release_notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Manifest;

    #[test]
    fn a_field_that_does_not_exist_yet_does_not_stop_reading() {
        let future = r#"{"identificador":"com.exemplo.app","versao":"9.0.0","arquivo":"a.zip",
            "tamanho":1,"impressao":"","novidades":"","campo_do_futuro":{"a":[1]}}"#;
        assert!(serde_json::from_str::<Manifest>(future).is_ok());
    }
}
