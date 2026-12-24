use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, KeyboardButton,
    MouseButton, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::caixa::EscolhaDoCartao;
use crate::medida;
use crate::peca::{Estado, Peca, Uso, alca, parte};

const GRUPO: &str = "cartao";

type Acao = Box<dyn Fn(&mut Window, &mut App)>;
type AoEscolher = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct CartaoDeItem {
    id: ElementId,
    nome: SharedString,
    formato: SharedString,
    foto: AnyElement,
    selo: Option<SharedString>,
    estado: Estado,
    acoes: Vec<AnyElement>,
    ao_escolher: Option<AoEscolher>,
    ao_abrir: Option<Acao>,
}

impl CartaoDeItem {
    pub fn novo(
        id: impl Into<ElementId>,
        nome: impl Into<SharedString>,
        formato: impl Into<SharedString>,
        foto: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            formato: formato.into(),
            foto: foto.into_any_element(),
            selo: None,
            estado: Estado::Comum,
            acoes: Vec::new(),
            ao_escolher: None,
            ao_abrir: None,
        }
    }

    pub fn selo(mut self, selo: impl Into<SharedString>) -> Self {
        self.selo = Some(selo.into());
        self
    }

    pub fn estado(mut self, estado: Estado) -> Self {
        self.estado = estado;
        self
    }

    pub fn acao(mut self, botao: impl IntoElement) -> Self {
        self.acoes.push(botao.into_any_element());
        self
    }

    pub fn ao_escolher(
        mut self,
        acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_escolher = Some(Box::new(acao));
        self
    }

    pub fn ao_abrir(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.ao_abrir = Some(Box::new(acao));
        self
    }
}

fn pede_para_abrir(clique: &ClickEvent) -> bool {
    match clique {
        ClickEvent::Keyboard(tecla) => tecla.button == KeyboardButton::Enter,
        ClickEvent::Mouse(_) | ClickEvent::Touch(_) => clique.click_count() == 2,
    }
}

pub(crate) fn selo(dizer: impl IntoElement, cx: &App) -> Div {
    let tema = cx.tema();
    com_estilo(div(), texto::ROTULO_PEQUENO)
        .flex()
        .flex_none()
        .items_center()
        .h(px(altura::CHIP))
        .px(px(espaco::E8))
        .rounded(px(raio::CELULA))
        .bg(tinta(tema.selo.fundo))
        .text_color(tinta(tema.selo.texto))
        .child(dizer)
}

pub(crate) fn barra_de_acoes(cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(espaco::E2))
        .p(px(espaco::E2))
        .rounded(px(raio::CONTROLE))
        .bg(tinta(cx.tema().fundo.flutuante))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

pub(crate) fn canto_de_cima(selo: Option<AnyElement>, acoes: Option<AnyElement>) -> Div {
    let depois_da_marca = 2.0 * medida::RECUO_DO_CANTO + altura::CHIP;
    div()
        .absolute()
        .top(px(medida::RECUO_DO_CANTO))
        .right(px(medida::RECUO_DO_CANTO))
        .left(px(depois_da_marca))
        .flex()
        .flex_wrap_reverse()
        .justify_end()
        .items_end()
        .gap(px(espaco::E4))
        .children(acoes)
        .children(selo)
}

impl RenderOnce for CartaoDeItem {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let foco = alca(&self.id, janela, cx);
        let com_teclado = janela.last_input_was_keyboard() && foco.contains_focused(janela, cx);
        let ativo = self.estado == Estado::Ativo;
        let cor_do_nome = if ativo {
            tema.texto_acento
        } else {
            tema.texto.forte
        };
        let foto = div()
            .relative()
            .w_full()
            .rounded(px(raio::CONTROLE))
            .child(self.foto)
            .child(EscolhaDoCartao::nova(parte(&self.id, "escolha"), ativo))
            .child(canto_de_cima(
                self.selo.map(|texto| selo(texto, cx).into_any_element()),
                (!self.acoes.is_empty()).then(|| {
                    barra_de_acoes(cx)
                        .when(!com_teclado, |acoes| {
                            acoes
                                .invisible()
                                .group_hover(GRUPO, |acoes| acoes.visible())
                        })
                        .children(self.acoes)
                        .into_any_element()
                }),
            ));
        let legenda = com_estilo(div(), texto::ROTULO_PEQUENO)
            .flex()
            .gap(px(espaco::E8))
            .justify_between()
            .h(px(medida::ALTURA_DA_LEGENDA))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle()
                    .text_color(tinta(cor_do_nome))
                    .child(self.nome.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(tinta(tema.texto.fraco))
                    .child(self.formato.clone()),
            );
        let (ao_escolher, ao_abrir) = (self.ao_escolher, self.ao_abrir);
        Peca::nova(
            self.id,
            Role::ListItem,
            format!("{}, {}", self.nome, self.formato),
            raio::CONTROLE,
        )
        .montar_com_foco(div(), &Uso::Livre, &foco, janela, cx)
        .group(GRUPO)
        .aria_selected(ativo)
        .flex()
        .flex_col()
        .gap(px(espaco::E4))
        .child(foto)
        .child(legenda)
        .on_click(move |clique, janela, cx| {
            if pede_para_abrir(clique) {
                if let Some(abrir) = &ao_abrir {
                    abrir(janela, cx);
                }
            } else if let Some(escolher) = &ao_escolher {
                escolher(clique, janela, cx);
            }
        })
    }
}
