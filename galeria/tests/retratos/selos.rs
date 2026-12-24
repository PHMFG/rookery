use std::sync::Arc;

use rookery_ui::{Acervo, ColunaDaLista, Quadro};

use crate::movimentos::fotos::Aves;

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

pub(crate) fn colunas() -> [ColunaDaLista; 4] {
    [
        ColunaDaLista::nova("Formato", 56.0),
        ColunaDaLista::nova("Medidas", 88.0).numero(),
        ColunaDaLista::nova("Tamanho", 64.0).numero(),
        ColunaDaLista::nova("Mudou em", 88.0),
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

impl Acervo for ComSelos {
    fn total(&self) -> usize {
        self.aves.total()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        self.aves.quadro(indice)
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        self.aves.miniatura(indice)
    }

    fn nome(&self, indice: usize) -> String {
        selada(indice).map_or_else(
            || self.aves.nome(indice),
            |selada| selada.arquivo.to_owned(),
        )
    }

    fn formato(&self, indice: usize) -> String {
        selada(indice).map_or_else(
            || self.aves.formato(indice),
            |selada| selada.formato.to_owned(),
        )
    }

    fn selo(&self, indice: usize) -> Option<String> {
        Some(selada(indice)?.selo.to_owned())
    }

    fn dado(&self, indice: usize, coluna: usize) -> String {
        let ficha = &FICHAS[indice % FICHAS.len()];
        match coluna {
            0 => self.formato(indice),
            1 => ficha.medidas.to_owned(),
            2 => ficha.tamanho.to_owned(),
            _ => ficha.mudou.to_owned(),
        }
    }
}
