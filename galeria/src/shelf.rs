use std::path::Path;
use std::sync::Mutex;

use rookery_search::ler;
use rookery_store::{Entrada, Erro, Leitor};
use rookery_tokens::{Color, neutral};
use rookery_ui::{Acervo, Quadro};

const SEM_MINIATURA: Quadro = Quadro {
    largura: 1.0,
    altura: 1.0,
    cor: neutral::N300,
};

pub(crate) struct Estante {
    entradas: Vec<Entrada>,
    leitor: Mutex<Leitor>,
}

impl Estante {
    pub fn procurar(pasta: &Path, escrito: &str) -> Result<Self, Erro> {
        let leitor = Leitor::abrir(pasta)?;
        let consulta = ler(escrito, &leitor.pastas()?)?.com_palavras();
        Ok(Self {
            entradas: leitor.procurar(&consulta)?,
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
        if entrada.largura == 0 || entrada.altura == 0 {
            return SEM_MINIATURA;
        }
        let [vermelho, verde, azul] = entrada.cor;
        Quadro {
            largura: f32::from(entrada.largura),
            altura: f32::from(entrada.altura),
            cor: Color::hex(u32::from_be_bytes([0, vermelho, verde, azul])),
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        let ordem = self.entradas.get(indice)?.ordem;
        self.leitor.lock().ok()?.miniatura(ordem).ok()?
    }

    fn dado(&self, indice: usize, _coluna: usize) -> String {
        let Entrada {
            largura, altura, ..
        } = self.entradas[indice];
        if largura == 0 || altura == 0 {
            return String::new();
        }
        format!("{largura} × {altura}")
    }
}
