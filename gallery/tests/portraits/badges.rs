use std::sync::Arc;

use rookery_ui::{ListColumn, Tile, TileSource};

use crate::motions::photos::Birds;

struct Sealed {
    file: &'static str,
    format: &'static str,
    badge: &'static str,
}

const SCULPTURE: Sealed = Sealed {
    file: "tuiuiu-no-ninho.glb",
    format: "GLB",
    badge: "3D",
};
const VIDEO: Sealed = Sealed {
    file: "beija-flor.mp4",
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
        size: "3,2 MB",
        modified: "22 dez. 2026",
    },
    ItemDetails {
        dimensions: "",
        size: "18,4 MB",
        modified: "9 dez. 2026",
    },
    ItemDetails {
        dimensions: "2048 × 2048",
        size: "940 KB",
        modified: "30 nov. 2026",
    },
    ItemDetails {
        dimensions: "6000 × 3960",
        size: "11,7 MB",
        modified: "4 out. 2026",
    },
    ItemDetails {
        dimensions: "1080 × 1920",
        size: "126 MB",
        modified: "17 ago. 2026",
    },
    ItemDetails {
        dimensions: "800 × 640",
        size: "88 KB",
        modified: "2 fev. 2026",
    },
];

pub(crate) fn columns() -> [ListColumn; 4] {
    [
        ListColumn::new("Formato", 56.0),
        ListColumn::new("Medidas", 88.0).number(),
        ListColumn::new("Tamanho", 64.0).number(),
        ListColumn::new("Mudou em", 88.0),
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
