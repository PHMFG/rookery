use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, Point, RenderOnce, Styled,
    Window, div, point, px, relative,
};
use rookery_tokens::{curva, espaco, tempo};

use crate::movimento::compasso::{agora, nascimento, no_proximo_quadro};
use crate::movimento::curva::entre;
use crate::movimento::deslocar::Deslocar;
use crate::movimento::marcha::Deslize;
use crate::peca::parte;

pub(crate) const ENTRE_CARTOES: Duration = Duration::from_millis(33);

#[derive(IntoElement)]
pub struct Ninhada {
    id: ElementId,
    colunas: usize,
    filhos: Vec<AnyElement>,
}

impl Ninhada {
    pub fn nova(id: impl Into<ElementId>, colunas: usize) -> Self {
        Self {
            id: id.into(),
            colunas: colunas.max(1),
            filhos: Vec::new(),
        }
    }
}

impl ParentElement for Ninhada {
    fn extend(&mut self, elementos: impl IntoIterator<Item = AnyElement>) {
        self.filhos.extend(elementos);
    }
}

fn desvio(
    primeira: Point<Pixels>,
    lugar: Point<Pixels>,
    indice: usize,
    nasceu: Instant,
    agora: Instant,
) -> Point<Pixels> {
    let deslize = Deslize::novo(tempo::DESLIZE, nasceu + ENTRE_CARTOES * indice as u32);
    let andado = deslize.andado(curva::MOLA, agora);
    let eixo = |de: Pixels, para: Pixels| px(entre(f32::from(de), f32::from(para), andado)) - para;
    point(eixo(primeira.x, lugar.x), eixo(primeira.y, lugar.y))
}

impl RenderOnce for Ninhada {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let primeira =
            janela.use_keyed_state(parte(&self.id, "primeira"), cx, |_, _| Point::default());
        let agora = agora(cx);
        let total = self.filhos.len() as u32;
        let nasceu = nascimento(self.id, janela, cx)
            .filter(|nasceu| agora < *nasceu + tempo::DESLIZE + ENTRE_CARTOES * total);
        if nasceu.is_some() {
            no_proximo_quadro(janela);
        }
        let largura = relative(1.0 / self.colunas as f32);
        let meio_vao = px(espaco::E12 / 2.0);
        let filhos = self.filhos.into_iter().enumerate().map(|(indice, filho)| {
            let primeira = primeira.clone();
            let peca = div().w(largura).p(meio_vao).child(filho);
            Deslocar::novo(peca, move |area, _, cx| {
                if indice == 0 {
                    primeira.update(cx, |primeira, _| *primeira = area.origin);
                }
                nasceu.map_or(Point::default(), |nasceu| {
                    desvio(*primeira.read(cx), area.origin, indice, nasceu, agora)
                })
            })
        });
        let filhos: Vec<Deslocar> = filhos.collect();
        div().flex().flex_wrap().m(-meio_vao).children(filhos)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todas_saem_do_lugar_da_primeira_e_chegam_ao_delas() {
        let nasceu = Instant::now();
        let em = |indice, ms| {
            desvio(
                point(px(0.0), px(0.0)),
                point(px(100.0), px(80.0)),
                indice,
                nasceu,
                nasceu + Duration::from_millis(ms),
            )
        };
        assert_eq!(em(3, 0), point(px(-100.0), px(-80.0)));
        assert_eq!(em(3, 99), point(px(-100.0), px(-80.0)));
        assert!(em(1, 120).x > em(3, 120).x);
        assert_eq!(em(3, 500), point(px(0.0), px(0.0)));
        assert!((0..50).any(|passo| em(1, passo * 10).x > px(5.0)));
    }
}
