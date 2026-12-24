use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, deferred, div, px,
};
use rookery_tokens::{curve, duration, height, radius, space};

use crate::appearance::{ComTema, tinta};
use crate::backdrop::Chao;
use crate::glyph_flight::{GlifoDaPlaca, NomeDaPlaca};
use crate::keyboard::Fechar;
use crate::layer::Camada;
use crate::motion::clock::{agora, no_proximo_quadro, parado};
use crate::motion::playback::Deslize;
use crate::popup_menu::cortina;
use crate::scroll_bar::{BarraDeRolagem, alca_de_rolagem};
use crate::size;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coluna {
    #[default]
    Aberta,
    Recolhida,
}

impl Coluna {
    pub fn outra(self) -> Self {
        match self {
            Self::Aberta => Self::Recolhida,
            Self::Recolhida => Self::Aberta,
        }
    }

    fn fim(self) -> f32 {
        match self {
            Self::Aberta => 1.0,
            Self::Recolhida => 0.0,
        }
    }
}

#[derive(IntoElement)]
pub struct Placa {
    nome: SharedString,
    canto: Option<AnyElement>,
    acoes: Vec<AnyElement>,
}

impl Placa {
    pub fn nova(nome: impl Into<SharedString>) -> Self {
        Self {
            nome: nome.into(),
            canto: None,
            acoes: Vec::new(),
        }
    }

    pub fn no_canto(mut self, botao: impl IntoElement) -> Self {
        self.canto = Some(botao.into_any_element());
        self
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
            .h(px(height::CONTROL))
            .gap(px(space::S8))
            .child(GlifoDaPlaca::novo(tema.on_accent))
            .child(NomeDaPlaca::novo("nome-da-placa".into(), self.nome.clone()));
        let placa = div()
            .id("placa")
            .role(Role::Banner)
            .aria_label(self.nome)
            .flex()
            .flex_none()
            .w_full()
            .justify_between()
            .relative()
            .child(
                Chao::novo(|tema| tema.accent)
                    .raio(radius::PANEL)
                    .da_placa(),
            )
            .on_mouse_down(MouseButton::Left, mover_janela);
        let acoes = div().flex().gap(px(space::S2)).children(self.acoes);
        match quebra {
            Quebra::Compacta => placa
                .items_center()
                .h(px(size::FAIXA))
                .pl(px(LUGAR_DOS_BOTOES_DA_JANELA))
                .pr(px(space::S8))
                .child(assinatura)
                .child(acoes.children(self.canto)),
            Quebra::Estreita | Quebra::Media | Quebra::Larga => placa
                .items_end()
                .h(px(size::ALTURA_DA_PLACA))
                .p(px(space::S12))
                .children(self.canto.map(no_canto_de_cima))
                .child(assinatura)
                .child(acoes),
        }
    }
}

fn no_canto_de_cima(botao: AnyElement) -> Div {
    div()
        .absolute()
        .top(px(space::S4))
        .right(px(space::S4))
        .child(botao)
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
    lateral: Coluna,
    detalhes: Coluna,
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
            lateral: Coluna::Aberta,
            detalhes: Coluna::Aberta,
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

    pub fn coluna_lateral(mut self, coluna: Coluna) -> Self {
        self.lateral = coluna;
        self
    }

    pub fn coluna_do_inspetor(mut self, coluna: Coluna) -> Self {
        self.detalhes = coluna;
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
        let lateral = (quebra >= Quebra::Media)
            .then(|| Asa::da("lateral", self.lateral, size::BARRA, janela, cx));
        let detalhes = (quebra == Quebra::Larga && self.inspetor.is_some())
            .then(|| Asa::da("detalhes", self.detalhes, size::INSPETOR, janela, cx));
        let recuo_das_ferramentas = match quebra {
            Quebra::Estreita => LUGAR_DOS_BOTOES_DA_JANELA,
            Quebra::Compacta => space::S8,
            Quebra::Media | Quebra::Larga => {
                let fechada = lateral.map_or(0.0, |asa| 1.0 - asa.aberta.clamp(0.0, 1.0));
                space::S8 + (LUGAR_DOS_BOTOES_DA_JANELA - space::S8) * fechada
            }
        };
        let painel = painel(self.ferramentas, self.painel, recuo_das_ferramentas);
        let inspetor = self.inspetor.map(|conteudo| {
            let rolagem = alca_de_rolagem("rolagem-do-inspetor".into(), janela, cx);
            inspetor(conteudo, &rolagem)
        });
        let (no_topo, na_lateral) = match quebra {
            Quebra::Compacta => (Some(self.placa), None),
            Quebra::Estreita | Quebra::Media | Quebra::Larga => (None, Some(self.placa)),
        };
        let rolagem = alca_de_rolagem("rolagem-da-barra".into(), janela, cx);
        let barra = barra(na_lateral, self.barra, &rolagem);
        let (barra_fixa, barra_solta) = if quebra >= Quebra::Media {
            (lateral.and_then(|asa| asa.vestir(barra, 0.0)), None)
        } else {
            let mostrada = (self.por_cima == PorCima::Barra).then(|| {
                barra
                    .p(px(space::S8))
                    .bg(tinta(cx.tema().chrome.background))
            });
            (None, mostrada)
        };
        let (inspetor_fixo, inspetor_solto) = if quebra == Quebra::Larga {
            let vestido = inspetor
                .zip(detalhes)
                .and_then(|(inspetor, asa)| asa.vestir(inspetor, space::S8));
            (vestido, None)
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
                .ml(px(lateral.map_or(0.0, Asa::invasao)))
                .mr(px(detalhes.map_or(0.0, Asa::invasao)))
                .child(painel)
                .children(fechar.clone().map(|recolher| {
                    cortina(Camada::Recolhido, move |janela, cx| recolher(janela, cx))
                }))
                .children(soltos);
        div()
            .id("moldura")
            .size_full()
            .relative()
            .flex()
            .p(px(space::S8))
            .child(Chao::novo(|tema| tema.chrome.background))
            .on_mouse_down(MouseButton::Left, mover_janela)
            .when(quebra == Quebra::Compacta, |moldura| {
                moldura.flex_col().gap(px(space::S8))
            })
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct Batida {
    de: f32,
    deslize: Deslize,
}

struct Recolhimento {
    coluna: Coluna,
    batida: Option<Batida>,
}

impl Recolhimento {
    fn aberta(&self, agora: Instant) -> f32 {
        let fim = self.coluna.fim();
        self.batida.map_or(fim, |batida| {
            let andado = batida.deslize.andado(curve::SPRING_SHORT, agora);
            batida.de + (fim - batida.de) * andado
        })
    }

    fn mudar(&mut self, coluna: Coluna, agora: Instant, parado: bool) {
        if coluna != self.coluna {
            let de = self.aberta(agora);
            self.batida = (!parado).then_some(Batida {
                de,
                deslize: Deslize::novo(duration::RESPONSE, agora),
            });
            self.coluna = coluna;
        }
        self.batida = self.batida.filter(|batida| !batida.deslize.acabou(agora));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Asa {
    aberta: f32,
    largura: f32,
}

impl Asa {
    fn da(
        id: &'static str,
        coluna: Coluna,
        largura: f32,
        janela: &mut Window,
        cx: &mut App,
    ) -> Self {
        let recolhimento = janela.use_keyed_state(id, cx, |_, _| Recolhimento {
            coluna,
            batida: None,
        });
        let (agora, parado) = (agora(cx), parado(cx));
        let (aberta, andando) = recolhimento.update(cx, |recolhimento, _| {
            recolhimento.mudar(coluna, agora, parado);
            (recolhimento.aberta(agora), recolhimento.batida.is_some())
        });
        if andando {
            no_proximo_quadro(janela);
        }
        Self { aberta, largura }
    }

    fn lugar(self) -> f32 {
        self.aberta * (self.largura + space::S8)
    }

    fn invasao(self) -> f32 {
        self.lugar().min(0.0)
    }

    fn vestir(self, coluna: Stateful<Div>, recuo: f32) -> Option<Div> {
        (self.aberta != 0.0).then(|| {
            div()
                .flex_none()
                .h_full()
                .w(px(self.lugar().max(0.0)))
                .child(coluna.h_full().ml(px(recuo)).w(px(self.largura)))
        })
    }
}

fn barra(placa: Option<Placa>, itens: Vec<AnyElement>, rolagem: &ScrollHandle) -> Stateful<Div> {
    regiao("barra", Role::Navigation, "Barra lateral")
        .flex_none()
        .rounded(px(radius::PANEL))
        .children(placa)
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("itens")
                        .track_scroll(rolagem)
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .w(px(size::BARRA))
                        .gap(px(space::S2))
                        .py(px(space::S8))
                        .overflow_y_scroll()
                        .children(itens),
                )
                .child(BarraDeRolagem::da_alca("rolagem", rolagem)),
        )
}

fn painel(ferramentas: Vec<AnyElement>, conteudo: AnyElement, recuo: f32) -> Stateful<Div> {
    let ferramentas = regiao("ferramentas", Role::Toolbar, "Ferramentas")
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(space::S8))
        .h(px(size::FAIXA))
        .pl(px(recuo))
        .pr(px(space::S8))
        .on_mouse_down(MouseButton::Left, mover_janela)
        .children(ferramentas);
    regiao("painel", Role::Main, "Conteúdo")
        .occlude()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .relative()
        .child(Chao::novo(|tema| tema.background.panel).raio(radius::PANEL))
        .child(ferramentas)
        .child(div().relative().flex_1().min_h_0().child(conteudo))
}

fn inspetor(conteudo: AnyElement, rolagem: &ScrollHandle) -> Stateful<Div> {
    regiao("inspetor", Role::Complementary, "Inspetor")
        .flex_none()
        .w(px(size::INSPETOR))
        .p(px(space::S16))
        .relative()
        .child(Chao::novo(|tema| tema.background.panel).raio(radius::PANEL))
        .child(
            div()
                .id("detalhes")
                .track_scroll(rolagem)
                .relative()
                .size_full()
                .overflow_y_scroll()
                .child(conteudo),
        )
        .child(BarraDeRolagem::da_alca("rolagem", rolagem))
}

fn por_cima(coluna: Stateful<Div>) -> impl IntoElement {
    deferred(
        coluna
            .absolute()
            .top_0()
            .bottom_0()
            .occlude()
            .shadow(size::flutua()),
    )
    .with_priority(Camada::Recolhido as usize)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_borda_passa_um_pouco_do_ponto_e_volta() {
        let inicio = Instant::now();
        let mut lateral = Recolhimento {
            coluna: Coluna::Aberta,
            batida: None,
        };
        lateral.mudar(Coluna::Recolhida, inicio, false);
        let em = |ms| {
            let aberta = lateral.aberta(inicio + std::time::Duration::from_millis(ms));
            Asa {
                aberta,
                largura: size::BARRA,
            }
            .lugar()
        };
        assert_eq!((em(0), em(333)), (192.0, 0.0));
        let menor = (0..=33).map(|passo| em(passo * 10)).fold(0.0, f32::min);
        assert!(menor < -1.0 && menor > -space::S8, "{menor}");
    }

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
