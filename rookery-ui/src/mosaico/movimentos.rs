use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Window, px};
use rookery_tokens::{Cor, curva, frente, raio, tempo};

use super::arranjo::{Arranjo, Olhar, Posto, a_caminho};
use crate::imagem::Miniatura;
use crate::movimento::desfiar::Desfiado;
use crate::movimento::frente::{Avanco, Lado};
use crate::movimento::marcha::{Deslize, Marcha};
use crate::movimento::pintura::{grade_de, pintar_celulas, recortar};
use crate::ninhada::ENTRE_CARTOES;

const CARTOES_EM_FILA: usize = 7;
const BATIDAS_ENTRE_FOTOS: u32 = 3;
const FOTOS_EM_FILA: u32 = 5;
const DEPOIS_DE_ROLAR: Duration = Duration::from_millis(300);

pub(super) type OndeEstava = Rc<dyn Fn(usize) -> Option<usize>>;

pub(super) struct Mudanca {
    pub antes: Arranjo,
    pub olhar: Olhar,
    pub onde_estava: OndeEstava,
    pub desde: Instant,
}

impl Mudanca {
    fn deslize(&self, vez: usize) -> Deslize {
        let espera = ENTRE_CARTOES * vez.min(CARTOES_EM_FILA) as u32;
        Deslize::novo(tempo::DESLIZE, self.desde + espera)
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        let ultimo = self.desde + ENTRE_CARTOES * CARTOES_EM_FILA as u32;
        agora >= ultimo + tempo::DESLIZE + tempo::TEXTO
    }

    pub fn posto(
        &self,
        indice: usize,
        vez: usize,
        novo: Posto,
        proporcao: f32,
        agora: Instant,
    ) -> Posto {
        let antigo = (self.onde_estava)(indice)
            .and_then(|indice| self.antes.disposicao.lugar_do(indice))
            .map(|lugar| self.antes.posto(&lugar, proporcao, self.olhar));
        let Some(antigo) = antigo else {
            return novo;
        };
        let andado = self.deslize(vez).andado(curva::MOLA, agora);
        Posto {
            foto: a_caminho(antigo.foto, novo.foto, andado),
            item: a_caminho(antigo.item, novo.item, andado),
            raio: novo.raio + (antigo.raio - novo.raio) * (1.0 - andado).clamp(0.0, 1.0),
        }
    }

    pub fn a_mostra(&self, indice: usize, vez: usize, agora: Instant) -> bool {
        (self.onde_estava)(indice).is_some() || self.deslize(vez).acabou(agora)
    }

    pub fn texto(&self, vez: usize, agora: Instant) -> f32 {
        let chegou = self.desde + tempo::DESLIZE + ENTRE_CARTOES * vez.min(CARTOES_EM_FILA) as u32;
        if agora < self.desde {
            return 0.0;
        }
        Deslize::novo(tempo::TEXTO, chegou).andado(curva::FREADA, agora)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Adeus {
    Desfiar,
    Cobrir,
    Ficar,
}

pub(super) struct Fantasma {
    pub foto: Bounds<Pixels>,
    pub item: Bounds<Pixels>,
    pub cor: Cor,
    pub imagem: Option<Miniatura>,
    pub adeus: Adeus,
    pub novo: Option<usize>,
}

pub(super) struct Despedida {
    pub fantasmas: Vec<Fantasma>,
    pub marcha: Marcha,
    pub rolagem: f64,
    pub esconde_os_novos: bool,
}

pub(super) fn pintar_foto(
    foto: Bounds<Pixels>,
    raio: f32,
    cor: Cor,
    imagem: Option<&Miniatura>,
    janela: &mut Window,
) {
    match imagem {
        Some(imagem) => {
            let _sem_espaco_na_gpu = janela.paint_image(
                foto,
                imagem.placa_cobrindo(foto),
                px(raio).into(),
                imagem.placa.clone(),
                0,
                false,
            );
        }
        None => crate::movimento::pintura::pintar_liso(foto, raio, cor, janela),
    }
}

impl Despedida {
    pub fn pintar(&self, rolagem: f64, cinza: Cor, agora: Instant, janela: &mut Window) {
        let subiu = px((self.rolagem - rolagem) as f32);
        for fantasma in &self.fantasmas {
            let mut foto = fantasma.foto;
            foto.origin.y += subiu;
            match fantasma.adeus {
                Adeus::Desfiar => fantasma.desfiar(foto, self.marcha.batida(agora), janela),
                Adeus::Cobrir => {
                    fantasma.mostrar(foto, janela);
                    let andado = self.marcha.andado(curva::FREADA, agora);
                    let cobriu =
                        Avanco::do_lado(Lado::Esquerda, frente::MEDIA, andado).na(grade_de(foto));
                    pintar_celulas(foto, raio::CONTROLE, cinza, cobriu, janela);
                }
                Adeus::Ficar => fantasma.mostrar(foto, janela),
            }
        }
    }
}

impl Fantasma {
    fn mostrar(&self, foto: Bounds<Pixels>, janela: &mut Window) {
        pintar_foto(foto, raio::CONTROLE, self.cor, self.imagem.as_ref(), janela);
    }

    fn desfiar(&self, foto: Bounds<Pixels>, batida: u32, janela: &mut Window) {
        let desfiado = Desfiado::novo(foto, batida);
        recortar(
            foto,
            |celula| desfiado.resta(celula),
            janela,
            |janela| self.mostrar(foto, janela),
        );
        desfiado.pintar_queda(foto, self.cor, janela);
    }
}

#[derive(Default)]
pub(super) struct Chegadas {
    marchas: HashMap<usize, Marcha>,
    onda: Option<(Instant, u32)>,
    rolou: Option<Instant>,
}

impl Chegadas {
    pub fn rolou(&mut self, agora: Instant) {
        self.rolou = Some(agora);
        self.marchas.clear();
    }

    pub fn esquecer(&mut self) {
        *self = Self::default();
    }

    pub fn chegar(&mut self, indice: usize, agora: Instant) {
        let rolando = self
            .rolou
            .is_some_and(|rolou| agora.saturating_duration_since(rolou) < DEPOIS_DE_ROLAR);
        if rolando {
            return;
        }
        let dura = tempo::CONTEUDO;
        let (inicio, ordem) = match self.onda {
            Some((inicio, ordem)) if agora < inicio + dura => (inicio, ordem + 1),
            Some(_) | None => (agora, 0),
        };
        self.onda = Some((inicio, ordem));
        let vez = tempo::BATIDA * (BATIDAS_ENTRE_FOTOS * ordem.min(FOTOS_EM_FILA));
        self.marchas
            .insert(indice, Marcha::nova(dura, (inicio + vez).max(agora)));
    }

    pub fn andado(&mut self, indice: usize, agora: Instant) -> f32 {
        let Some(marcha) = self.marchas.get(&indice) else {
            return 1.0;
        };
        if marcha.acabou(agora) {
            self.marchas.remove(&indice);
            return 1.0;
        }
        marcha.andado(curva::FREADA, agora)
    }

    pub fn proxima(&self, agora: Instant) -> Option<Instant> {
        self.marchas
            .values()
            .filter_map(|marcha| marcha.proxima(agora))
            .min()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn comeca_em(chegadas: &Chegadas, indice: usize, inicio: Instant) -> Option<u32> {
        let marcha = chegadas.marchas.get(&indice)?;
        (0..60).find(|batida| marcha.batida(inicio + tempo::BATIDA * *batida) == 1)
    }

    #[test]
    fn as_fotos_abrem_em_fila_ate_a_sexta() {
        let inicio = Instant::now();
        let mut chegadas = Chegadas::default();
        for indice in 0..8 {
            chegadas.chegar(indice, inicio);
        }
        let comecos: Vec<_> = (0..8)
            .map(|indice| comeca_em(&chegadas, indice, inicio))
            .collect();
        assert_eq!(
            comecos,
            [0, 3, 6, 9, 12, 15, 15, 15].map(Some),
            "cada uma três batidas depois"
        );
    }

    #[test]
    fn foto_que_chega_na_rolagem_nao_anima() {
        let inicio = Instant::now();
        let mut chegadas = Chegadas::default();
        chegadas.rolou(inicio);
        chegadas.chegar(1, inicio + Duration::from_millis(100));
        assert_eq!(chegadas.andado(1, inicio + Duration::from_millis(100)), 1.0);
        chegadas.chegar(2, inicio + Duration::from_millis(400));
        assert!(chegadas.andado(2, inicio + Duration::from_millis(400)) < 1.0);
    }

    #[test]
    fn onda_nova_comeca_do_zero_quando_a_anterior_acabou() {
        let inicio = Instant::now();
        let mut chegadas = Chegadas::default();
        chegadas.chegar(0, inicio);
        chegadas.chegar(1, inicio);
        let depois = inicio + tempo::CONTEUDO * 2;
        chegadas.chegar(9, depois);
        assert_eq!(comeca_em(&chegadas, 9, depois), Some(0));
    }
}
