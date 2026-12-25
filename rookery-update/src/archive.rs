use std::fs::{self, File};
use std::io::{BufReader, Read, Seek};
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;
use zip::read::ExtractOptions;
use zip::result::ZipError;

use crate::Error;

const MAX_APP_SIZE: u64 = 4 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 100_000;

pub(crate) fn extract(archive: &Path, destination: &Path) -> Result<PathBuf, Error> {
    let file = File::open(archive).map_err(Error::file(archive))?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(translate_error)?;
    let app = destination.join(app_name(&zip)?);
    let options = ExtractOptions::default()
        .with_size_limit(MAX_APP_SIZE)
        .enforce_header_consistency(true);
    zip.extract_with_options(destination, options)
        .map_err(translate_error)?;
    reject_outside_symlinks(&app, &app.canonicalize().map_err(Error::file(&app))?)?;
    Ok(app)
}

fn reject_outside_symlinks(folder: &Path, app: &Path) -> Result<(), Error> {
    for entry in fs::read_dir(folder).map_err(Error::file(folder))? {
        let entry = entry.map_err(Error::file(folder))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(Error::file(&path))?;
        if file_type.is_dir() {
            reject_outside_symlinks(&path, app)?;
        } else if file_type.is_symlink() && !is_inside(&path, app) {
            return Err(invalid_package("a link points outside the app"));
        }
    }
    Ok(())
}

fn is_inside(link: &Path, app: &Path) -> bool {
    link.canonicalize()
        .is_ok_and(|target| target.starts_with(app))
}

fn app_name<R: Read + Seek>(zip: &ZipArchive<R>) -> Result<String, Error> {
    if zip.len() > MAX_FILES {
        return Err(invalid_package("too many files"));
    }
    if zip.has_duplicate_names() {
        return Err(invalid_package("two files have the same name"));
    }
    let mut app = None;
    for name in zip.file_names() {
        let name = name.map_err(translate_error)?;
        let root = root(&name)?;
        match &app {
            None => app = Some(root),
            Some(first) if *first == root => {}
            Some(_) => return Err(invalid_package("more than one folder at the top level")),
        }
    }
    app.filter(|name| name.ends_with(".app"))
        .ok_or_else(|| invalid_package("no .app at the top level"))
}

fn root(name: &str) -> Result<String, Error> {
    let mut parts = Path::new(name).components();
    let first = match parts.next() {
        Some(Component::Normal(part)) => part.to_string_lossy().into_owned(),
        _ => return Err(invalid_package("a path leads outside the folder")),
    };
    if parts.all(|part| matches!(part, Component::Normal(_))) {
        Ok(first)
    } else {
        Err(invalid_package("a path leads outside the folder"))
    }
}

fn translate_error(cause: ZipError) -> Error {
    match cause {
        ZipError::Io(cause) if cause.raw_os_error().is_some() => Error::File {
            path: PathBuf::from("the folder of the new version"),
            cause,
        },
        _ => invalid_package(&cause.to_string()),
    }
}

fn invalid_package(cause: &str) -> Error {
    Error::InvalidPackage(cause.to_owned())
}
