use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use image::ImageFormat;
use rusqlite::OptionalExtension;

use crate::backup::backups_folder;
use crate::connection::now;
use crate::reader::ChangeKind;
use crate::{Error, Fingerprint, Library};

const RESCUED_FOLDER: &str = "thumbnails-without-original";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RescuedThumbnails {
    pub folder: PathBuf,
    pub count: usize,
}

impl Library {
    pub(crate) fn rescue_orphan_thumbnails(
        &self,
        loose: &[Fingerprint],
    ) -> Result<Option<RescuedThumbnails>, Error> {
        if loose.is_empty() || !self.was_restored_from_backup()? {
            return Ok(None);
        }
        let name = format!("{RESCUED_FOLDER}-{}", now());
        let folder = backups_folder(&self.folder)?.join(name);
        let mut count = 0;
        for fingerprint in loose {
            let Some(data) = self.orphan_thumbnail(*fingerprint)? else {
                continue;
            };
            fs::create_dir_all(&folder).map_err(Error::file(&folder))?;
            write(
                &folder.join(format!("{fingerprint}.{}", extension(&data))),
                &data,
            )?;
            count += 1;
        }
        Ok((count > 0).then_some(RescuedThumbnails { folder, count }))
    }

    fn was_restored_from_backup(&self) -> Result<bool, Error> {
        Ok(self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM change WHERE kind = ?1)",
            [ChangeKind::RolledBack.code()],
            |row| row.get(0),
        )?)
    }

    fn orphan_thumbnail(&self, fingerprint: Fingerprint) -> Result<Option<Vec<u8>>, Error> {
        Ok(self
            .connection
            .query_row(
                "SELECT data FROM thumbnails.thumbnail WHERE fingerprint = ?1
                 AND fingerprint NOT IN (SELECT fingerprint FROM content)",
                [fingerprint],
                |row| row.get(0),
            )
            .optional()?)
    }
}

fn extension(data: &[u8]) -> &'static str {
    match image::guess_format(data) {
        Ok(ImageFormat::Png) => "png",
        _ => "jpg",
    }
}

fn write(destination: &Path, data: &[u8]) -> Result<(), Error> {
    File::create(destination)
        .and_then(|mut file| {
            file.write_all(data)?;
            file.sync_all()
        })
        .map_err(Error::file(destination))
}
