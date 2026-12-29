use std::sync::Arc;

use rookery_ui::{Icon, Tile, TileSource};

use crate::motions::photos::Birds;

struct File {
    name: &'static str,
    format: &'static str,
    icon: Icon,
}

const FILES: [File; 5] = [
    File {
        name: "dawn-chorus.wav",
        format: "WAV",
        icon: Icon::Audio,
    },
    File {
        name: "nest-box.step",
        format: "STEP",
        icon: Icon::Model3d,
    },
    File {
        name: "field-guide.woff2",
        format: "WOFF2",
        icon: Icon::Font,
    },
    File {
        name: "migration-map.webloc",
        format: "WEBLOC",
        icon: Icon::Link,
    },
    File {
        name: "sightings.csv",
        format: "CSV",
        icon: Icon::Note,
    },
];

pub(crate) struct MixedFiles {
    birds: Arc<Birds>,
}

impl MixedFiles {
    pub fn new(count: usize) -> Arc<Self> {
        Arc::new(Self {
            birds: Birds::new(0..count),
        })
    }
}

fn file(index: usize) -> Option<&'static File> {
    (index % 2 == 1).then(|| &FILES[index / 2 % FILES.len()])
}

impl TileSource for MixedFiles {
    fn total(&self) -> usize {
        self.birds.total()
    }

    fn tile(&self, index: usize) -> Tile {
        let tile = self.birds.tile(index);
        match file(index) {
            Some(_) => Tile {
                width: 1.0,
                height: 1.0,
                ..tile
            },
            None => tile,
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        match file(index) {
            Some(_) => None,
            None => self.birds.thumbnail(index),
        }
    }

    fn name(&self, index: usize) -> String {
        file(index).map_or_else(|| self.birds.name(index), |file| file.name.to_owned())
    }

    fn format(&self, index: usize) -> String {
        file(index).map_or_else(|| self.birds.format(index), |file| file.format.to_owned())
    }

    fn icon(&self, index: usize) -> Option<Icon> {
        file(index).map(|file| file.icon)
    }
}
