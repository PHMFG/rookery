use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{Color, height, neutral, radius, stroke};

use crate::appearance::{ComTema, tinta};
use crate::color_copy::{Copia, copiar, resposta};
use crate::control::{Peca, Uso, alca, com_alvo_minimo, contorno_interno, foco_visivel, parte};
use crate::motion::background::{Fundo, Tons};
use crate::size;
use crate::tooltip::Dica;

const CORES_DA_PALETA: usize = 6;
const QUASE_PRETO: f64 = 1.35;

fn codigo(cor: Color) -> SharedString {
    format!("#{:06X}", cor.rgba() >> 8).into()
}

fn quase_preta(cor: Color) -> bool {
    cor.contrast(neutral::N950) < QUASE_PRETO
}

fn sobre(cor: Color) -> Color {
    if cor.contrast(neutral::N0) > cor.contrast(neutral::N950) {
        neutral::N0
    } else {
        neutral::N950
    }
}

fn com_cor(peca: Div, cor: Color, cx: &App) -> Div {
    peca.bg(tinta(cor)).when(quase_preta(cor), |peca| {
        peca.border(px(stroke::THIN))
            .border_color(tinta(cx.tema().border.swatch))
    })
}

fn toque(cor: Color) -> Tons {
    Tons {
        bicada: Some(sobre(cor)),
        ..Tons::default()
    }
}

#[derive(IntoElement)]
pub struct AmostraDeCor {
    id: ElementId,
    cor: Color,
}

impl AmostraDeCor {
    pub fn nova(id: impl Into<ElementId>, cor: Color) -> Self {
        Self { id: id.into(), cor }
    }
}

impl RenderOnce for AmostraDeCor {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let (cor, codigo) = (self.cor, codigo(self.cor));
        let copia = Copia::da(parte(&self.id, "copia"), janela, cx);
        let resposta = resposta(&copia, cor, janela, cx);
        let tinta_da_amostra = com_cor(div(), cor, cx)
            .relative()
            .flex_none()
            .size(px(height::CHIP))
            .rounded(px(radius::CELL))
            .child(Fundo::novo(
                parte(&self.id, "toque"),
                radius::CELL,
                toque(cor),
            ))
            .children(resposta);
        let peca = Peca::nova(
            self.id,
            Role::Button,
            format!("Copiar {codigo}"),
            radius::CELL,
        )
        .recuar_anel((size::ALVO_MINIMO - height::CHIP) / 2.0)
        .montar(div(), &Uso::Livre, janela, cx)
        .flex_none()
        .when(!copia.read(cx).feita(), |peca| {
            peca.tooltip_show_delay(Dica::espera(cx))
                .tooltip(Dica::nova(codigo.clone()).ao_passar())
        })
        .child(tinta_da_amostra)
        .on_click(move |_, _, cx| copiar(&copia, &codigo, cx));
        com_alvo_minimo(peca, height::CHIP)
    }
}

#[derive(IntoElement)]
pub struct Paleta {
    id: ElementId,
    cores: Vec<Color>,
}

impl Paleta {
    pub fn nova(id: impl Into<ElementId>, cores: impl IntoIterator<Item = Color>) -> Self {
        Self {
            id: id.into(),
            cores: cores.into_iter().take(CORES_DA_PALETA).collect(),
        }
    }
}

fn pedaco(
    indice: usize,
    total: usize,
    cor: Color,
    janela: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id = ElementId::from(("cor", indice));
    let codigo = codigo(cor);
    let copia = Copia::da(parte(&id, "copia"), janela, cx);
    let resposta = resposta(&copia, cor, janela, cx);
    let foco = alca(&id, janela, cx);
    let com_foco = foco_visivel(&foco, janela);
    let curva = px(radius::CONTROL);
    com_cor(div(), cor, cx)
        .id(id.clone())
        .role(Role::Button)
        .aria_label(format!("Copiar {codigo}"))
        .aria_position_in_set(indice + 1)
        .aria_size_of_set(total)
        .track_focus(&foco)
        .relative()
        .flex_1()
        .h_full()
        .when(indice == 0, |peca| peca.rounded_l(curva))
        .when(indice + 1 == total, |peca| peca.rounded_r(curva))
        .when(com_foco, |peca| {
            peca.child(contorno_interno(radius::CELL, sobre(cor)))
        })
        .when(!copia.read(cx).feita(), |peca| {
            peca.tooltip_show_delay(Dica::espera(cx))
                .tooltip(Dica::nova(codigo.clone()).ao_passar())
        })
        .child(Fundo::novo(parte(&id, "toque"), 0.0, toque(cor)))
        .children(resposta)
        .on_click(move |_, _, cx| copiar(&copia, &codigo, cx))
}

impl RenderOnce for Paleta {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let total = self.cores.len();
        janela.with_element_namespace(self.id.clone(), |janela| {
            let pedacos: Vec<_> = self
                .cores
                .into_iter()
                .enumerate()
                .map(|(indice, cor)| pedaco(indice, total, cor, janela, cx).into_any_element())
                .collect();
            div()
                .id(self.id)
                .role(Role::Group)
                .aria_label("Paleta")
                .flex()
                .w_full()
                .h(px(height::CONTROL))
                .children(pedacos)
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_codigo_tem_seis_letras_e_nao_leva_a_opacidade() {
        assert_eq!(codigo(Color::hex(0x00_5D_FF)), "#005DFF");
        assert_eq!(codigo(Color::hex(0x0A0A0A).with_opacity(45)), "#0A0A0A");
    }

    #[test]
    fn so_o_quase_preto_ganha_contorno() {
        assert!(quase_preta(Color::hex(0x000000)) && quase_preta(Color::hex(0x141414)));
        assert!(!quase_preta(Color::hex(0x5A3A2A)) && !quase_preta(Color::hex(0xFFFFFF)));
    }
}
