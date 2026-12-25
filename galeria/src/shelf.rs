use std::path::Path;
use std::sync::Mutex;

use rookery_search::parse;
use rookery_store::{Error, ItemEntry, Reader};
use rookery_tokens::{Color, neutral};
use rookery_ui::{Tile, TileSource};

const NO_THUMBNAIL: Tile = Tile {
    width: 1.0,
    height: 1.0,
    color: neutral::N300,
};

pub(crate) struct Shelf {
    entries: Vec<ItemEntry>,
    reader: Mutex<Reader>,
}

impl Shelf {
    pub fn search(folder: &Path, typed: &str) -> Result<Self, Error> {
        let reader = Reader::open(folder)?;
        let query = parse(typed, &reader.folders()?)?.with_words();
        Ok(Self {
            entries: reader.find(&query)?,
            reader: Mutex::new(reader),
        })
    }
}

impl TileSource for Shelf {
    fn total(&self) -> usize {
        self.entries.len()
    }

    fn tile(&self, index: usize) -> Tile {
        let entry = &self.entries[index];
        if entry.width == 0 || entry.height == 0 {
            return NO_THUMBNAIL;
        }
        let [red, green, blue] = entry.color;
        Tile {
            width: f32::from(entry.width),
            height: f32::from(entry.height),
            color: Color::hex(u32::from_be_bytes([0, red, green, blue])),
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        let sequence = self.entries.get(index)?.sequence;
        self.reader.lock().ok()?.thumbnail(sequence).ok()?
    }

    fn data(&self, index: usize, _column: usize) -> String {
        let ItemEntry { width, height, .. } = self.entries[index];
        if width == 0 || height == 0 {
            return String::new();
        }
        format!("{width} × {height}")
    }
}
