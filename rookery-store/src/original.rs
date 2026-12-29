use std::ffi::OsStr;
use std::fs::{self, File, Permissions};
use std::io;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::source::Source;
use crate::{Error, Fingerprint, ItemId, disk_space};

const READ_ONLY: u32 = 0o444;
const FINDER_LOCK_FLAGS: u32 = 0x0006_0006;

pub(crate) struct CopiedFile {
    pub fingerprint: Fingerprint,
    pub bytes: u64,
    pub extension: String,
    pub path: PathBuf,
}

pub(crate) fn originals_folder(folder: &Path) -> PathBuf {
    folder.join("originals")
}

pub(crate) fn files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut list: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name() != ".DS_Store")
        .flat_map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => files(&entry.path()),
            Ok(kind) if kind.is_file() => vec![entry.path()],
            _ => Vec::new(),
        })
        .collect();
    list.sort();
    list
}

pub(crate) fn same_file(one: &Path, other: &Path) -> bool {
    match (fs::metadata(one), fs::metadata(other)) {
        (Ok(one), Ok(other)) => (one.dev(), one.ino()) == (other.dev(), other.ino()),
        _ => false,
    }
}

pub(crate) fn is_intact(path: &Path, fingerprint: Fingerprint, bytes: u64) -> bool {
    fs::metadata(path).is_ok_and(|data| data.len() == bytes)
        && compute(path).is_ok_and(|(present, _)| present == fingerprint)
}

pub(crate) fn move_altered_aside(folder: &Path, altered: &Path) -> Result<(), Error> {
    let Some(name) = altered.file_name() else {
        return Ok(());
    };
    let altered_folder = folder.join("backups").join("altered");
    fs::create_dir_all(&altered_folder).map_err(Error::file(&altered_folder))?;
    let destination = altered_folder.join(format!("{}-{}", ItemId::new(), name.to_string_lossy()));
    match fs::rename(altered, &destination) {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound => Err(Error::file(altered)(cause)),
        _ => Ok(()),
    }
}

pub(crate) fn incoming_folder(folder: &Path) -> PathBuf {
    originals_folder(folder).join(".incoming")
}

pub(crate) fn path(folder: &Path, fingerprint: Fingerprint, extension: &str) -> PathBuf {
    let name = fingerprint.to_string();
    let destination = originals_folder(folder).join(&name[..2]).join(&name);
    if extension.is_empty() {
        destination
    } else {
        destination.with_extension(extension)
    }
}

pub(crate) fn copy(folder: &Path, source: Source<'_>) -> Result<CopiedFile, Error> {
    let entry = incoming_folder(folder);
    fs::create_dir_all(&entry).map_err(Error::file(&entry))?;
    source.require_space(folder)?;
    let temporary = entry.join(ItemId::new().to_string());
    let result = receive(folder, source, &temporary);
    match fs::remove_file(&temporary) {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound && result.is_ok() => {
            Err(Error::File {
                path: temporary,
                cause,
            })
        }
        _ => result,
    }
}

pub(crate) fn compute(path: &Path) -> Result<(Fingerprint, u64), Error> {
    read_through(path).map_err(Error::file(path))
}

pub(crate) fn fingerprint(path: &Path) -> io::Result<Fingerprint> {
    read_through(path).map(|(fingerprint, _)| fingerprint)
}

fn read_through(path: &Path) -> io::Result<(Fingerprint, u64)> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(File::open(path)?)?;
    Ok((Fingerprint::new(hasher.finalize().into()), hasher.count()))
}

pub(crate) fn extension(source: &Path) -> String {
    source
        .extension()
        .and_then(OsStr::to_str)
        .filter(|text| {
            text.len() <= 12 && text.chars().all(|letter| letter.is_ascii_alphanumeric())
        })
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

pub(crate) fn duplicate(source: &Path, destination: &Path) -> Result<u64, Error> {
    let copied = if is_locked(source) {
        copy_contents_only(source, destination)
    } else {
        fs::copy(source, destination)
    };
    let bytes = copied.map_err(|cause| disk_space::translate(cause, source, 0))?;
    seal(destination, bytes)?;
    Ok(bytes)
}

pub(crate) fn seal(written: &Path, bytes: u64) -> Result<(), Error> {
    fs::set_permissions(written, Permissions::from_mode(READ_ONLY))
        .map_err(Error::file(written))?;
    let file = File::open(written).map_err(Error::file(written))?;
    rustix::fs::fsync(&file).map_err(|cause| disk_space::translate(cause.into(), written, bytes))
}

fn is_locked(source: &Path) -> bool {
    fs::metadata(source).is_ok_and(|data| data.st_flags() & FINDER_LOCK_FLAGS != 0)
}

fn copy_contents_only(source: &Path, destination: &Path) -> io::Result<u64> {
    io::copy(
        &mut File::open(source)?,
        &mut File::create_new(destination)?,
    )
}

pub(crate) fn put_in_place(temporary: &Path, destination: &Path) -> Result<(), Error> {
    if let Some(subfolder) = destination.parent() {
        fs::create_dir_all(subfolder).map_err(Error::file(subfolder))?;
    }
    fs::rename(temporary, destination).map_err(Error::file(destination))
}

fn receive(folder: &Path, source: Source<'_>, temporary: &Path) -> Result<CopiedFile, Error> {
    source.write_to(temporary)?;
    let (fingerprint, bytes) = compute(temporary)?;
    let present_files = find(folder, fingerprint);
    let good = present_files
        .iter()
        .find(|present| is_intact(present, fingerprint, bytes));
    let path = if let Some(good) = good {
        good.clone()
    } else {
        let destination = if let Some(altered) = present_files.first() {
            move_altered_aside(folder, altered)?;
            altered.clone()
        } else {
            path(folder, fingerprint, &source.extension())
        };
        put_in_place(temporary, &destination)?;
        destination
    };
    Ok(CopiedFile {
        fingerprint,
        bytes,
        extension: extension(&path),
        path,
    })
}

fn find(folder: &Path, fingerprint: Fingerprint) -> Vec<PathBuf> {
    let without_extension = path(folder, fingerprint, "");
    let (Some(subfolder), Some(name)) = (without_extension.parent(), without_extension.file_name())
    else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(subfolder) else {
        return Vec::new();
    };
    let mut present_files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|present| present.file_stem() == Some(name))
        .collect();
    present_files.sort();
    present_files
}
