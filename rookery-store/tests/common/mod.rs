#![allow(dead_code, reason = "each test file uses a part")]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};
use rookery_store::{Author, ItemId, Library};
use tempfile::TempDir;

const DISK: &str = "ROOKERY_TEST_DISK";

pub fn folder() -> TempDir {
    env::var_os(DISK)
        .map_or_else(tempfile::tempdir, tempfile::tempdir_in)
        .expect("the temporary folder opens")
}

pub fn open(folder: &Path) -> Library {
    open_as(folder, Author::screen("test"))
}

pub fn open_as(folder: &Path, author: Author) -> Library {
    Library::open_or_create(folder, author).expect("the library opens")
}

pub fn image(folder: &Path, name: &str, color: [u8; 3]) -> PathBuf {
    let path = folder.join(name);
    RgbImage::from_pixel(800, 400, Rgb(color))
        .save(&path)
        .expect("the test image is written");
    path
}

pub fn text(folder: &Path, name: &str, content: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, content).expect("the test file is written");
    path
}

pub fn add_text(library: &mut Library, name: &str, content: &str) -> ItemId {
    let outside = folder();
    let source = text(outside.path(), name, content);
    library.add(&source).expect("the test file is added").item()
}

pub fn files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.expect("the folder can be read").path())
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}
