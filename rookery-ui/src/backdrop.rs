use gpui::{
    App, Bounds, IntoElement, Pixels, Point, RenderOnce, Styled, Window, canvas, point, px,
};
use rookery_tokens::{Color, ColorMode, Theme, cell, curve, front};

use crate::appearance::{ComTema, Papel, lado_da_noite, noite, papel, revoada, tema_final};
use crate::motion::bands::Celula;
use crate::motion::clock::{agora, na_batida};
use crate::motion::front::{Frente, Lado};
use crate::motion::painting::{pintar_celulas, pintar_liso};
use crate::stage::lugar_do_glifo;

type Tom = fn(&Theme) -> Color;

#[derive(IntoElement)]
pub struct Chao {
    tom: Tom,
    raio: f32,
    so_a_placa: bool,
}

impl Chao {
    pub fn novo(tom: fn(&Theme) -> Color) -> Self {
        Self {
            tom,
            raio: 0.0,
            so_a_placa: false,
        }
    }

    pub fn raio(mut self, raio: f32) -> Self {
        self.raio = raio;
        self
    }

    pub(crate) fn da_placa(mut self) -> Self {
        self.so_a_placa = true;
        self
    }
}

fn na_grade_da_janela(area: Bounds<Pixels>, celula: Celula) -> (Celula, Point<f32>) {
    let inicio = |lado: Pixels| f32::from(lado) / cell::MOTION;
    let (x, y) = (
        inicio(area.left()) + celula.coluna as f32,
        inicio(area.top()) + celula.linha as f32,
    );
    let na_janela = Celula {
        coluna: x.max(0.0) as usize,
        linha: y.max(0.0) as usize,
    };
    (na_janela, Point { x, y })
}

fn em_celulas(tamanho: Pixels) -> f32 {
    f32::from(tamanho) / cell::MOTION
}

pub(crate) fn pintar_chao(
    area: Bounds<Pixels>,
    raio: f32,
    tom: Tom,
    so_a_placa: bool,
    janela: &mut Window,
    cx: &App,
) {
    let agora = agora(cx);
    let cor = tom(&cx.tema());
    if papel(cx).is_some()
        && let Some(noite) = noite(cx)
    {
        let (antes, depois) = (tom(&noite.antes), tom(&tema_final(cx)));
        let altura = em_celulas(janela.viewport_size().height);
        let frente = Frente::nova(altura, front::WINDOW);
        let andado = noite.marcha.andado(curve::S, agora);
        let lado = lado_da_noite(&noite);
        let acesa = |celula| {
            let (na_janela, lugar) = na_grade_da_janela(area, celula);
            let distancia = match lado {
                Lado::Baixo => altura - lugar.y - 1.0,
                _ => lugar.y,
            };
            frente.passou(distancia.max(0.0), na_janela, andado)
        };
        pintar_liso(area, raio, antes, janela);
        pintar_celulas(area, raio, depois, acesa, janela);
        return;
    }
    let Some(revoada) = revoada(cx).filter(|_| papel(cx) != Some(Papel::Fantasma)) else {
        return pintar_liso(area, raio, cor, janela);
    };
    let depois = tema_final(cx);
    if depois.mode == ColorMode::Dark && !so_a_placa {
        return pintar_liso(area, raio, tom(&depois), janela);
    }
    let meio = lugar_do_glifo(janela, cx).unwrap_or_else(|| point(px(0.0), px(0.0)));
    let (x, y) = (em_celulas(meio.x), em_celulas(meio.y));
    let tela = janela.viewport_size();
    let maior = (em_celulas(tela.width) - x).hypot(em_celulas(tela.height) - y);
    let frente = Frente::nova(maior, front::MEDIUM);
    let andado = revoada.marcha.andado(curve::S, agora);
    let acesa = |celula| {
        let (na_janela, lugar) = na_grade_da_janela(area, celula);
        let distancia = (lugar.x + 0.5 - x).hypot(lugar.y + 0.5 - y);
        frente.passou(distancia, na_janela, andado)
    };
    pintar_liso(area, raio, tom(&revoada.antes), janela);
    pintar_celulas(area, raio, tom(&depois), acesa, janela);
    na_batida(revoada.marcha.proxima(agora), janela, cx);
}

impl RenderOnce for Chao {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Self {
            tom,
            raio,
            so_a_placa,
        } = self;
        canvas(
            |_, _, _| (),
            move |area, (), janela, cx| pintar_chao(area, raio, tom, so_a_placa, janela, cx),
        )
        .absolute()
        .inset(px(0.0))
    }
}
