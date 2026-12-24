#![allow(dead_code, reason = "cada arquivo de teste usa uma parte")]

use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};
use rookery_store::{Author, ItemId, Library};
use tempfile::TempDir;

pub fn folder() -> TempDir {
    tempfile::tempdir().expect("a pasta temporária abre")
}

pub fn open(folder: &Path) -> Library {
    open_as(folder, Author::screen("teste"))
}

pub fn open_as(folder: &Path, author: Author) -> Library {
    Library::open_or_create(folder, author).expect("a biblioteca abre")
}

pub fn image(folder: &Path, name: &str, color: [u8; 3]) -> PathBuf {
    let path = folder.join(name);
    RgbImage::from_pixel(800, 400, Rgb(color))
        .save(&path)
        .expect("a imagem de teste é gravada");
    path
}

pub fn text(folder: &Path, name: &str, content: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, content).expect("o arquivo de teste é gravado");
    path
}

pub fn add_text(library: &mut Library, name: &str, content: &str) -> ItemId {
    let outside = folder();
    let source = text(outside.path(), name, content);
    library
        .add(&source)
        .expect("o arquivo de teste entra")
        .item()
}

pub fn files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.expect("a pasta pode ser lida").path())
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}
