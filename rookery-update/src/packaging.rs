use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use blake3::Hasher;
use zip::ZipWriter;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;

use crate::identity::{Identity, Seal};
use crate::manifest::{MAX_PACKAGE_SIZE, Manifest};
use crate::workshop::remove_if_present;
use crate::{Error, archive};

pub fn package(app: &Path, archive: &Path) -> Result<(), Error> {
    let name = file_name_text(app)?;
    let output = File::create_new(archive).map_err(Error::file(archive))?;
    let mut zip = ZipWriter::new(output);
    add_entry(&mut zip, app, &name)?;
    zip.finish()
        .map_err(ZipError::into)
        .and_then(|output| output.sync_all())
        .map_err(Error::file(archive))
}

fn add_entry(zip: &mut ZipWriter<File>, source: &Path, name: &str) -> Result<(), Error> {
    let metadata = fs::symlink_metadata(source).map_err(Error::file(source))?;
    let options = SimpleFileOptions::default()
        .unix_permissions(deletable_permissions(metadata.permissions().mode()))
        .large_file(metadata.len() > u64::from(u32::MAX));
    if metadata.is_symlink() {
        let target = fs::read_link(source).map_err(Error::file(source))?;
        zip.add_symlink_from_path(name, target, options)
            .map_err(ZipError::into)
            .map_err(Error::file(source))
    } else if metadata.is_dir() {
        zip.add_directory(name, options)
            .map_err(ZipError::into)
            .map_err(Error::file(source))?;
        add_contents(zip, source, name)
    } else {
        zip.start_file(name, options)
            .map_err(ZipError::into)
            .and_then(|()| io::copy(&mut File::open(source)?, zip))
            .map(drop)
            .map_err(Error::file(source))
    }
}

const fn deletable_permissions(mode: u32) -> u32 {
    const OWNER_WRITE: u32 = 0o200;
    const NO_WRITE_BY_OTHERS: u32 = 0o755;
    (mode | OWNER_WRITE) & NO_WRITE_BY_OTHERS
}

fn add_contents(zip: &mut ZipWriter<File>, folder: &Path, name: &str) -> Result<(), Error> {
    let mut entries = fs::read_dir(folder)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(Error::file(folder))?;
    entries.sort();
    for entry in entries {
        let name = format!("{name}/{}", file_name_text(&entry)?);
        add_entry(zip, &entry, &name)?;
    }
    Ok(())
}

pub fn describe(archive: &Path, release_notes: &str) -> Result<String, Error> {
    let file = name_github_keeps(archive)?;
    let identity = identity_of_package(archive)?;
    let mut hasher = Hasher::new();
    let size = File::open(archive)
        .and_then(|reader| hasher.update_reader(reader).map(|updated| updated.count()))
        .map_err(Error::file(archive))?;
    if size > MAX_PACKAGE_SIZE {
        return Err(Error::ResponseTooLarge {
            limit: MAX_PACKAGE_SIZE,
        });
    }
    serde_json::to_string_pretty(&Manifest {
        identifier: identity.identifier,
        version: identity.version,
        file,
        size,
        fingerprint: hasher.finalize().to_string(),
        release_notes: release_notes.trim().to_owned(),
    })
    .map_err(|cause| Error::UnreadableManifest(cause.to_string()))
}

fn identity_of_package(archive: &Path) -> Result<Identity, Error> {
    let check_dir = archive.with_extension("conferencia");
    remove_if_present(&check_dir)?;
    fs::create_dir(&check_dir).map_err(Error::file(&check_dir))?;
    let identity = archive::extract(archive, &check_dir).and_then(|app| {
        Seal::of_app(&app)?.require(&app)?;
        Identity::of_app(&app)
    });
    remove_if_present(&check_dir)?;
    identity
}

fn name_github_keeps(archive: &Path) -> Result<String, Error> {
    let name = file_name_text(archive)?;
    if name
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | '.'))
    {
        Ok(name)
    } else {
        Err(Error::InvalidPackage(format!(
            "the name {name} can only contain unaccented letters, numbers, periods, and hyphens"
        )))
    }
}

fn file_name_text(path: &Path) -> Result<String, Error> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| Error::InvalidPackage(format!("unreadable name in {}", path.display())))
}
