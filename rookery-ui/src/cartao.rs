use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, KeyboardButton,
    MouseButton, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::interruptor::{Marcacao, caixa_da_marca};
use crate::medida;
use crate::peca::{Estado, Peca, Uso, alca, anel, cor_do_anel};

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

fn selo(texto_do_selo: SharedString, cx: &App) -> impl IntoElement {
    let tema = cx.tema();
    com_estilo(div(), texto::ROTULO_PEQUENO)
        .absolute()
        .right(px(espaco::E8))
        .bottom(px(espaco::E8))
        .flex()
        .items_center()
        .h(px(altura::CHIP))
        .px(px(espaco::E4))
        .rounded(px(raio::CELULA))
        .bg(tinta(tema.selo.fundo))
        .text_color(tinta(tema.selo.texto))
        .child(texto_do_selo)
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
            .children(self.selo.map(|texto| selo(texto, cx)))
            .when(ativo, |foto| {
                foto.child(anel(raio::CONTROLE, cor_do_anel(janela, cx)))
                    .child(
                        div()
                            .absolute()
                            .top(px(espaco::E8))
                            .left(px(espaco::E8))
                            .child(caixa_da_marca(Marcacao::Marcada, cx)),
                    )
            })
            .child(
                div()
                    .absolute()
                    .top(px(espaco::E4))
                    .right(px(espaco::E4))
                    .flex()
                    .gap(px(espaco::E2))
                    .when(!com_teclado, |acoes| {
                        acoes
                            .invisible()
                            .group_hover(GRUPO, |acoes| acoes.visible())
                    })
                    .rounded(px(raio::CONTROLE))
                    .bg(tinta(tema.fundo.flutuante))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(self.acoes),
            );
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
