use std::path::Path;
use std::sync::Mutex;

use rookery_search::parse;
use rookery_store::{Error, ItemEntry, Reader};
use rookery_tokens::{Color, neutral};
use rookery_ui::{Acervo, Quadro};

const SEM_MINIATURA: Quadro = Quadro {
    largura: 1.0,
    altura: 1.0,
    cor: neutral::N300,
};

pub(crate) struct Estante {
    entradas: Vec<ItemEntry>,
    leitor: Mutex<Reader>,
}

impl Estante {
    pub fn procurar(pasta: &Path, escrito: &str) -> Result<Self, Error> {
        let leitor = Reader::open(pasta)?;
        let consulta = parse(escrito, &leitor.folders()?)?.with_words();
        Ok(Self {
            entradas: leitor.find(&consulta)?,
            leitor: Mutex::new(leitor),
        })
    }
}

impl Acervo for Estante {
    fn total(&self) -> usize {
        self.entradas.len()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        let entrada = &self.entradas[indice];
        if entrada.width == 0 || entrada.height == 0 {
            return SEM_MINIATURA;
        }
        let [vermelho, verde, azul] = entrada.color;
        Quadro {
            largura: f32::from(entrada.width),
            altura: f32::from(entrada.height),
            cor: Color::hex(u32::from_be_bytes([0, vermelho, verde, azul])),
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        let ordem = self.entradas.get(indice)?.sequence;
        self.leitor.lock().ok()?.thumbnail(ordem).ok()?
    }

    fn dado(&self, indice: usize, _coluna: usize) -> String {
        let ItemEntry {
            width: largura,
            height: altura,
            ..
        } = self.entradas[indice];
        if largura == 0 || altura == 0 {
            return String::new();
        }
        format!("{largura} × {altura}")
    }
}
