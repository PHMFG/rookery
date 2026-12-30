use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{App, ClipboardEntry, ClipboardItem, Image};
use rookery::store::{Error, ItemId, Library, format_day};
use rookery::ui::read_clipboard;

pub enum Arrival {
    Files(Vec<PathBuf>),
    Image(Image),
}

pub fn copied(cx: &App) -> Option<Arrival> {
    arrival(read_clipboard(cx)?)
}

pub fn arrival(copied: ClipboardItem) -> Option<Arrival> {
    copied.into_entries().find_map(|entry| match entry {
        ClipboardEntry::ExternalPaths(files) => Some(Arrival::Files(files.paths().to_vec())),
        ClipboardEntry::Image(image) => Some(Arrival::Image(image)),
        ClipboardEntry::String(_) => None,
    })
}

pub fn add_image(library: &mut Library, image: &Image) -> Result<ItemId, Error> {
    let name = todays_name(image)?;
    Ok(library.add_bytes(&name, &image.bytes)?.item())
}

fn todays_name(image: &Image) -> Result<String, Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let day = format_day(now.as_millis() as i64)?;
    Ok(format!("Pasted image {day}.{}", image.format.extension()))
}
