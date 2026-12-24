use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, LibraryId};

const FILE_NAME: &str = "biblioteca.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryLocation {
    #[serde(rename = "biblioteca")]
    pub library: LibraryId,
    #[serde(rename = "caminho")]
    pub path: PathBuf,
}

pub struct UserSettings {
    folder: PathBuf,
}

impl UserSettings {
    pub fn for_user() -> Option<Self> {
        env::home_dir().map(|home| Self::at(home.join("Library/Application Support/Rookery")))
    }

    pub fn at(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    pub fn library(&self) -> Option<LibraryLocation> {
        let written = fs::read(self.folder.join(FILE_NAME)).ok()?;
        serde_json::from_slice(&written).ok()
    }

    pub fn remember(&self, library: LibraryId, path: &Path) -> Result<(), Error> {
        let path = fs::canonicalize(path).map_err(Error::file(path))?;
        let source_url = LibraryLocation { library, path };
        let written = serde_json::to_vec_pretty(&source_url).map_err(Error::UnreadableQuery)?;
        fs::create_dir_all(&self.folder).map_err(Error::file(&self.folder))?;
        let destination = self.folder.join(FILE_NAME);
        let temporary = self
            .folder
            .join(format!("{FILE_NAME}.{}", std::process::id()));
        fs::write(&temporary, written).map_err(Error::file(&temporary))?;
        fs::rename(&temporary, &destination).map_err(Error::file(&destination))
    }
}
