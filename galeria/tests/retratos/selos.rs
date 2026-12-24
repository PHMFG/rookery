use std::sync::Arc;

use rookery_ui::{Acervo, Quadro};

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
}
