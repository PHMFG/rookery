use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Div, Global, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::medida;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dica {
    nome: SharedString,
    atalho: Option<SharedString>,
}

struct OutraAcabouDeFechar;

impl Global for OutraAcabouDeFechar {}

impl Dica {
    pub fn nova(nome: impl Into<SharedString>) -> Self {
        Self {
            nome: nome.into(),
            atalho: None,
        }
    }

    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self {
        self.atalho = Some(atalho.into());
        self
    }

    pub fn ao_passar(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        move |_, cx| {
            let dica = cx.new(|_| self.clone());
            cx.observe_release(&dica, |_, cx| anotar_fechamento(cx))
                .detach();
            dica.into()
        }
    }

    pub fn espera(cx: &App) -> Duration {
        if cx.has_global::<OutraAcabouDeFechar>() {
            Duration::ZERO
        } else {
            medida::ESPERA_DA_DICA
        }
    }
}

fn anotar_fechamento(cx: &mut App) {
    cx.set_global(OutraAcabouDeFechar);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(medida::ESPERA_DA_DICA).await;
        cx.update(|cx| {
            if cx.has_global::<OutraAcabouDeFechar>() {
                cx.remove_global::<OutraAcabouDeFechar>();
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

impl Render for Dica {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        balao(self.nome.clone(), self.atalho.clone(), cx)
    }
}

pub(crate) fn balao(nome: SharedString, atalho: Option<SharedString>, cx: &App) -> Div {
    let tema = cx.tema();
    com_estilo(div(), texto::ROTULO_PEQUENO)
        .flex()
        .items_center()
        .gap(px(espaco::E8))
        .h(px(altura::CONTROLE))
        .px(px(espaco::E8))
        .rounded(px(raio::CONTROLE))
        .bg(tinta(tema.fundo.inverso))
        .text_color(tinta(tema.texto.inverso))
        .whitespace_nowrap()
        .child(nome)
        .children(atalho)
}
