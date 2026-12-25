use std::sync::Arc;

use rookery_ui::{ListColumn, Tile, TileSource};

use crate::motions::photos::Birds;

struct Sealed {
    file: &'static str,
    format: &'static str,
    badge: &'static str,
}

const SCULPTURE: Sealed = Sealed {
    file: "jabiru-on-the-nest.glb",
    format: "GLB",
    badge: "3D",
};
const VIDEO: Sealed = Sealed {
    file: "swallow-tailed-hummingbird.mp4",
    format: "MP4",
    badge: "0:12",
};

struct ItemDetails {
    dimensions: &'static str,
    size: &'static str,
    modified: &'static str,
}

const DETAILS: [ItemDetails; 6] = [
    ItemDetails {
        dimensions: "4032 × 3024",
        size: "3.2 MB",
        modified: "Dec 22, 2026",
    },
    ItemDetails {
        dimensions: "",
        size: "18.4 MB",
        modified: "Dec 9, 2026",
    },
    ItemDetails {
        dimensions: "2048 × 2048",
        size: "940 KB",
        modified: "Nov 30, 2026",
    },
    ItemDetails {
        dimensions: "6000 × 3960",
        size: "11.7 MB",
        modified: "Oct 4, 2026",
    },
    ItemDetails {
        dimensions: "1080 × 1920",
        size: "126 MB",
        modified: "Aug 17, 2026",
    },
    ItemDetails {
        dimensions: "800 × 640",
        size: "88 KB",
        modified: "Feb 2, 2026",
    },
];

pub(crate) fn columns() -> [ListColumn; 4] {
    [
        ListColumn::new("Format", 56.0),
        ListColumn::new("Dimensions", 88.0).number(),
        ListColumn::new("Size", 64.0).number(),
        ListColumn::new("Modified", 88.0),
    ]
}

pub(crate) struct ManyBadgedTiles {
    birds: Arc<Birds>,
}

impl ManyBadgedTiles {
    pub fn new(count: usize) -> Arc<Self> {
        Arc::new(Self {
            birds: Birds::new(0..count),
        })
    }
}

fn sealed(index: usize) -> Option<Sealed> {
    match index % 6 {
        1 => Some(SCULPTURE),
        4 => Some(VIDEO),
        _ => None,
    }
}

impl TileSource for ManyBadgedTiles {
    fn total(&self) -> usize {
        self.birds.total()
    }

    fn tile(&self, index: usize) -> Tile {
        self.birds.tile(index)
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        self.birds.thumbnail(index)
    }

    fn name(&self, index: usize) -> String {
        sealed(index).map_or_else(|| self.birds.name(index), |sealed| sealed.file.to_owned())
    }

    fn format(&self, index: usize) -> String {
        sealed(index).map_or_else(
            || self.birds.format(index),
            |sealed| sealed.format.to_owned(),
        )
    }

    fn badge(&self, index: usize) -> Option<String> {
        Some(sealed(index)?.badge.to_owned())
    }

    fn data(&self, index: usize, column: usize) -> String {
        let details = &DETAILS[index % DETAILS.len()];
        match column {
            0 => self.format(index),
            1 => details.dimensions.to_owned(),
            2 => details.size.to_owned(),
            _ => details.modified.to_owned(),
        }
    }
}
