use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, deferred, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, glifo, tinta};
use crate::camada::Camada;
use crate::medida;
use crate::menu::cortina;
use crate::teclado::Fechar;

const LARGURA_DO_INSPETOR: f32 = 1120.0;
const LARGURA_DA_BARRA: f32 = 800.0;
const LARGURA_COMPACTA: f32 = 560.0;
const LUGAR_DOS_BOTOES_DA_JANELA: f32 = 68.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quebra {
    Compacta,
    Estreita,
    Media,
    Larga,
}

impl Quebra {
    pub fn da_largura(largura: Pixels) -> Self {
        if largura >= px(LARGURA_DO_INSPETOR) {
            Self::Larga
        } else if largura >= px(LARGURA_DA_BARRA) {
            Self::Media
        } else if largura >= px(LARGURA_COMPACTA) {
            Self::Estreita
        } else {
            Self::Compacta
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PorCima {
    #[default]
    Nada,
    Barra,
    Inspetor,
}

#[derive(IntoElement)]
pub struct Placa {
    nome: SharedString,
    acoes: Vec<AnyElement>,
}

impl Placa {
    pub fn nova(nome: impl Into<SharedString>) -> Self {
        Self {
            nome: nome.into(),
            acoes: Vec::new(),
        }
    }

    pub fn acao(mut self, botao: impl IntoElement) -> Self {
        self.acoes.push(botao.into_any_element());
        self
    }
}

impl RenderOnce for Placa {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let quebra = Quebra::da_largura(janela.viewport_size().width);
        let assinatura = div()
            .flex()
            .items_center()
            .h(px(altura::CONTROLE))
            .gap(px(espaco::E8))
            .child(glifo(cx).na_placa(tema.sobre_acento))
            .child(
                com_estilo(div(), texto::MARCA_PEQUENA)
                    .text_color(tinta(tema.sobre_acento))
                    .child(self.nome.clone()),
            );
        let placa = div()
            .id("placa")
            .role(Role::Banner)
            .aria_label(self.nome)
            .flex()
            .flex_none()
            .w_full()
            .justify_between()
            .rounded(px(raio::PAINEL))
            .bg(tinta(tema.acento))
            .on_mouse_down(MouseButton::Left, mover_janela)
            .child(assinatura)
            .child(div().flex().gap(px(espaco::E2)).children(self.acoes));
        match quebra {
            Quebra::Compacta => placa
                .items_center()
                .h(px(medida::FAIXA))
                .pl(px(LUGAR_DOS_BOTOES_DA_JANELA))
                .pr(px(espaco::E8)),
            Quebra::Estreita | Quebra::Media | Quebra::Larga => placa
                .items_end()
                .h(px(medida::ALTURA_DA_PLACA))
                .p(px(espaco::E12)),
        }
    }
}

fn mover_janela(evento: &MouseDownEvent, janela: &mut Window, _cx: &mut App) {
    if janela.default_prevented() {
        return;
    }
    janela.prevent_default();
    if evento.click_count == 2 {
        janela.titlebar_double_click();
    } else {
        janela.start_window_move();
    }
}

type AoRecolher = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Moldura {
    placa: Placa,
    barra: Vec<AnyElement>,
    ferramentas: Vec<AnyElement>,
    painel: AnyElement,
    inspetor: Option<AnyElement>,
    por_cima: PorCima,
    ao_recolher: Option<AoRecolher>,
}

impl Moldura {
    pub fn nova(placa: Placa, painel: impl IntoElement) -> Self {
        Self {
            placa,
            barra: Vec::new(),
            ferramentas: Vec::new(),
            painel: painel.into_any_element(),
            inspetor: None,
            por_cima: PorCima::Nada,
            ao_recolher: None,
        }
    }

    pub fn na_barra(mut self, item: impl IntoElement) -> Self {
        self.barra.push(item.into_any_element());
        self
    }

    pub fn ferramenta(mut self, ferramenta: impl IntoElement) -> Self {
        self.ferramentas.push(ferramenta.into_any_element());
        self
    }

    pub fn inspetor(mut self, inspetor: impl IntoElement) -> Self {
        self.inspetor = Some(inspetor.into_any_element());
        self
    }

    pub fn por_cima(mut self, por_cima: PorCima) -> Self {
        self.por_cima = por_cima;
        self
    }

    pub fn ao_recolher(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.ao_recolher = Some(Rc::new(acao));
        self
    }
}

impl RenderOnce for Moldura {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let quebra = Quebra::da_largura(janela.viewport_size().width);
        let painel = painel(self.ferramentas, self.painel, quebra, cx);
        let inspetor = self.inspetor.map(|conteudo| inspetor(conteudo, cx));
        let (no_topo, na_lateral) = match quebra {
            Quebra::Compacta => (Some(self.placa), None),
            Quebra::Estreita | Quebra::Media | Quebra::Larga => (None, Some(self.placa)),
        };
        let barra = barra(na_lateral, self.barra);
        let (barra_fixa, barra_solta) = if quebra >= Quebra::Media {
            (Some(barra), None)
        } else {
            let mostrada = (self.por_cima == PorCima::Barra)
                .then(|| barra.p(px(espaco::E8)).bg(tinta(cx.tema().chassi.fundo)));
            (None, mostrada)
        };
        let (inspetor_fixo, inspetor_solto) = if quebra == Quebra::Larga {
            (inspetor, None)
        } else {
            (
                None,
                inspetor.filter(|_| self.por_cima == PorCima::Inspetor),
            )
        };
        let soltos = [
            barra_solta.map(|barra| barra.left_0()),
            inspetor_solto.map(|inspetor| inspetor.right_0()),
        ]
        .into_iter()
        .flatten()
        .map(por_cima);
        let fechar = self
            .ao_recolher
            .filter(|_| self.por_cima != PorCima::Nada && quebra != Quebra::Larga);
        let meio =
            div()
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(painel)
                .children(fechar.clone().map(|recolher| {
                    cortina(Camada::Recolhido, move |janela, cx| recolher(janela, cx))
                }))
                .children(soltos);
        div()
            .id("moldura")
            .size_full()
            .flex()
            .gap(px(espaco::E8))
            .p(px(espaco::E8))
            .bg(tinta(cx.tema().chassi.fundo))
            .on_mouse_down(MouseButton::Left, mover_janela)
            .when(quebra == Quebra::Compacta, Styled::flex_col)
            .when_some(fechar, |moldura, recolher| {
                moldura.on_action(move |_: &Fechar, janela, cx| recolher(janela, cx))
            })
            .children(no_topo)
            .children(barra_fixa)
            .child(meio)
            .children(inspetor_fixo)
    }
}

fn regiao(id: &'static str, papel: Role, nome: &'static str) -> Stateful<Div> {
    div().id(id).role(papel).aria_label(nome).flex().flex_col()
}

fn barra(placa: Option<Placa>, itens: Vec<AnyElement>) -> Stateful<Div> {
    regiao("barra", Role::Navigation, "Barra lateral")
        .flex_none()
        .rounded(px(raio::PAINEL))
        .children(placa)
        .child(
            div()
                .id("itens")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w(px(medida::BARRA))
                .gap(px(espaco::E2))
                .py(px(espaco::E8))
                .overflow_y_scroll()
                .children(itens),
        )
}

fn painel(
    ferramentas: Vec<AnyElement>,
    conteudo: AnyElement,
    quebra: Quebra,
    cx: &App,
) -> Stateful<Div> {
    let ferramentas = regiao("ferramentas", Role::Toolbar, "Ferramentas")
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(espaco::E8))
        .h(px(medida::FAIXA))
        .px(px(espaco::E8))
        .when(quebra == Quebra::Estreita, |ferramentas| {
            ferramentas.pl(px(LUGAR_DOS_BOTOES_DA_JANELA))
        })
        .on_mouse_down(MouseButton::Left, mover_janela)
        .children(ferramentas);
    regiao("painel", Role::Main, "Conteúdo")
        .occlude()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .rounded(px(raio::PAINEL))
        .bg(tinta(cx.tema().fundo.painel))
        .child(ferramentas)
        .child(div().relative().flex_1().min_h_0().child(conteudo))
}

fn inspetor(conteudo: AnyElement, cx: &App) -> Stateful<Div> {
    regiao("inspetor", Role::Complementary, "Inspetor")
        .flex_none()
        .w(px(medida::INSPETOR))
        .p(px(espaco::E16))
        .rounded(px(raio::PAINEL))
        .bg(tinta(cx.tema().fundo.painel))
        .overflow_y_scroll()
        .child(conteudo)
}

fn por_cima(coluna: Stateful<Div>) -> impl IntoElement {
    deferred(
        coluna
            .absolute()
            .top_0()
            .bottom_0()
            .occlude()
            .shadow(medida::flutua()),
    )
    .with_priority(Camada::Recolhido as usize)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_faixa_de_largura_tem_a_sua_quebra() {
        let quebras = [344.0, 559.0, 560.0, 799.0, 800.0, 1119.0, 1120.0, 1440.0]
            .map(|largura| Quebra::da_largura(px(largura)));
        assert_eq!(
            quebras,
            [
                Quebra::Compacta,
                Quebra::Compacta,
                Quebra::Estreita,
                Quebra::Estreita,
                Quebra::Media,
                Quebra::Media,
                Quebra::Larga,
                Quebra::Larga,
            ]
        );
    }
}
