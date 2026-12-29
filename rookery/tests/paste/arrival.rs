use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{App, ClipboardEntry, Image};
use rookery::store::{Error, ItemId, Library, format_day};
use rookery::ui::read_clipboard;

pub enum Arrival {
    Files(Vec<PathBuf>),
    Image(Image),
}

pub fn copied(cx: &App) -> Option<Arrival> {
    read_clipboard(cx)?
        .into_entries()
        .find_map(|entry| match entry {
            ClipboardEntry::ExternalPaths(files) => Some(Arrival::Files(files.paths().to_vec())),
            ClipboardEntry::Image(image) => Some(Arrival::Image(image)),
            ClipboardEntry::String(_) => None,
        })
}

pub fn add_image(library: &mut Library, image: &Image) -> Result<ItemId, Error> {
    let folder = tempfile::tempdir().map_err(|cause| Error::File {
        path: std::env::temp_dir(),
        cause,
    })?;
    let file = folder.path().join(todays_name(image)?);
    std::fs::write(&file, &image.bytes).map_err(|cause| Error::File {
        path: file.clone(),
        cause,
    })?;
    Ok(library.add(&file)?.item())
}

fn todays_name(image: &Image) -> Result<String, Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let day = format_day(now.as_millis() as i64)?;
    Ok(format!("Pasted image {day}.{}", image.format.extension()))
}
