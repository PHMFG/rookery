use std::sync::Arc;

use rookery_ui::{ListColumn, Tile, TileSource};

use crate::motions::photos::Aves;

struct Selada {
    arquivo: &'static str,
    formato: &'static str,
    selo: &'static str,
}

const ESCULTURA: Selada = Selada {
    arquivo: "tuiuiu-no-ninho.glb",
    formato: "GLB",
    selo: "3D",
};
const VIDEO: Selada = Selada {
    arquivo: "beija-flor.mp4",
    formato: "MP4",
    selo: "0:12",
};

struct Ficha {
    medidas: &'static str,
    tamanho: &'static str,
    mudou: &'static str,
}

const FICHAS: [Ficha; 6] = [
    Ficha {
        medidas: "4032 × 3024",
        tamanho: "3,2 MB",
        mudou: "22 dez. 2026",
    },
    Ficha {
        medidas: "",
        tamanho: "18,4 MB",
        mudou: "9 dez. 2026",
    },
    Ficha {
        medidas: "2048 × 2048",
        tamanho: "940 KB",
        mudou: "30 nov. 2026",
    },
    Ficha {
        medidas: "6000 × 3960",
        tamanho: "11,7 MB",
        mudou: "4 out. 2026",
    },
    Ficha {
        medidas: "1080 × 1920",
        tamanho: "126 MB",
        mudou: "17 ago. 2026",
    },
    Ficha {
        medidas: "800 × 640",
        tamanho: "88 KB",
        mudou: "2 fev. 2026",
    },
];

pub(crate) fn colunas() -> [ListColumn; 4] {
    [
        ListColumn::new("Formato", 56.0),
        ListColumn::new("Medidas", 88.0).number(),
        ListColumn::new("Tamanho", 64.0).number(),
        ListColumn::new("Mudou em", 88.0),
    ]
}

pub(crate) struct ComSelos {
    aves: Arc<Aves>,
}

impl ComSelos {
    pub fn novas(quantas: usize) -> Arc<Self> {
        Arc::new(Self {
            aves: Aves::novas(0..quantas),
        })
    }
}

fn selada(indice: usize) -> Option<Selada> {
    match indice % 6 {
        1 => Some(ESCULTURA),
        4 => Some(VIDEO),
        _ => None,
    }
}

impl TileSource for ComSelos {
    fn total(&self) -> usize {
        self.aves.total()
    }

    fn tile(&self, indice: usize) -> Tile {
        self.aves.tile(indice)
    }

    fn thumbnail(&self, indice: usize) -> Option<Vec<u8>> {
        self.aves.thumbnail(indice)
    }

    fn name(&self, indice: usize) -> String {
        selada(indice).map_or_else(
            || self.aves.name(indice),
            |selada| selada.arquivo.to_owned(),
        )
    }

    fn format(&self, indice: usize) -> String {
        selada(indice).map_or_else(
            || self.aves.format(indice),
            |selada| selada.formato.to_owned(),
        )
    }

    fn badge(&self, indice: usize) -> Option<String> {
        Some(selada(indice)?.selo.to_owned())
    }

    fn data(&self, indice: usize, coluna: usize) -> String {
        let ficha = &FICHAS[indice % FICHAS.len()];
        match coluna {
            0 => self.format(indice),
            1 => ficha.medidas.to_owned(),
            2 => ficha.tamanho.to_owned(),
            _ => ficha.mudou.to_owned(),
        }
    }
}
