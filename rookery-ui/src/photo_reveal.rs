use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Styled,
    Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, duration, front, radius};

use crate::motion::bands::Celula;
use crate::motion::clock::{agora, na_batida, parado};
use crate::motion::front::{Avanco, Origem};
use crate::motion::painting::{grade_de, pintar_celulas};
use crate::motion::playback::Marcha;

const BATIDAS_ENTRE_CARTOES: u32 = 3;
const CARTOES_EM_FILA: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carga {
    Esperando,
    Pronta,
}

pub(crate) fn marcha_da_chegada(ordem: usize, agora: Instant) -> Marcha {
    let vez = u32::try_from(ordem)
        .unwrap_or(CARTOES_EM_FILA)
        .min(CARTOES_EM_FILA);
    let desde = agora + duration::BEAT * (BATIDAS_ENTRE_CARTOES * vez);
    Marcha::nova(duration::CONTENT, desde)
}

pub(crate) fn pintar_cobertura(
    area: Bounds<Pixels>,
    raio: f32,
    cor: Color,
    andado: f32,
    janela: &mut Window,
) {
    let avanco = Avanco {
        origem: Origem::Canto,
        largura: front::MEDIUM,
        andado,
    };
    let abriu = avanco.na(grade_de(area));
    pintar_celulas(area, raio, cor, |celula: Celula| !abriu(celula), janela);
}

struct Abertura {
    carga: Carga,
    marcha: Option<Marcha>,
}

impl Abertura {
    fn mudar(&mut self, carga: Carga, ordem: usize, agora: Instant, parado: bool) {
        if carga != self.carga {
            let chegou = carga == Carga::Pronta && !parado;
            self.marcha = chegou.then(|| marcha_da_chegada(ordem, agora));
            self.carga = carga;
        }
        self.marcha = self.marcha.filter(|marcha| !marcha.acabou(agora));
    }

    fn andado(&self, agora: Instant) -> f32 {
        match (self.carga, self.marcha) {
            (Carga::Esperando, _) => 0.0,
            (Carga::Pronta, None) => 1.0,
            (Carga::Pronta, Some(marcha)) => marcha.andado(curve::EASE_OUT, agora),
        }
    }
}

#[derive(IntoElement)]
pub struct Chegada {
    id: ElementId,
    cor: Color,
    carga: Carga,
    foto: AnyElement,
    raio: f32,
    ordem: usize,
}

impl Chegada {
    pub fn nova(
        id: impl Into<ElementId>,
        cor: Color,
        carga: Carga,
        foto: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            cor,
            carga,
            foto: foto.into_any_element(),
            raio: radius::CONTROL,
            ordem: 0,
        }
    }

    pub fn ordem(mut self, ordem: usize) -> Self {
        self.ordem = ordem;
        self
    }

    pub fn raio(mut self, raio: f32) -> Self {
        self.raio = raio;
        self
    }
}

impl RenderOnce for Chegada {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let (cor, carga, raio, ordem) = (self.cor, self.carga, self.raio, self.ordem);
        let abertura = janela.use_keyed_state(self.id, cx, |_, _| Abertura {
            carga,
            marcha: None,
        });
        let cobertura = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let (agora, parado) = (agora(cx), parado(cx));
                let (andado, proxima) = abertura.update(cx, |abertura, _| {
                    abertura.mudar(carga, ordem, agora, parado);
                    let proxima = abertura.marcha.and_then(|marcha| marcha.proxima(agora));
                    (abertura.andado(agora), proxima)
                });
                if andado < 1.0 {
                    pintar_cobertura(area, raio, cor, andado, janela);
                }
                na_batida(proxima, janela, cx);
            },
        )
        .absolute()
        .inset(px(0.0));
        div().relative().child(self.foto).child(cobertura)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn foto_que_ja_estava_pronta_nao_anima() {
        let inicio = Instant::now();
        let mut abertura = Abertura {
            carga: Carga::Pronta,
            marcha: None,
        };
        abertura.mudar(Carga::Pronta, 0, inicio, false);
        assert_eq!(abertura.andado(inicio), 1.0);
    }

    #[test]
    fn cada_cartao_sai_tres_batidas_depois_ate_o_sexto() {
        let inicio = Instant::now();
        let comeco = |ordem| {
            (0..40).find(|batida| {
                marcha_da_chegada(ordem, inicio).batida(inicio + duration::BEAT * *batida) == 1
            })
        };
        assert_eq!(
            [0, 1, 5, 6, 400].map(comeco),
            [Some(0), Some(3), Some(15), Some(15), Some(15)]
        );
    }

    #[test]
    fn com_movimento_reduzido_a_foto_aparece_pronta() {
        let inicio = Instant::now();
        let mut abertura = Abertura {
            carga: Carga::Esperando,
            marcha: None,
        };
        abertura.mudar(Carga::Pronta, 3, inicio, true);
        assert_eq!(abertura.andado(inicio), 1.0);
    }
}
