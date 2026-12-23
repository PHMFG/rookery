use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Div, Global, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::desdobra::{Desdobra, Folha};
use crate::medida;
use crate::movimento::compasso::agora;
use crate::movimento::entrada::surgir;

#[derive(Clone, Debug, PartialEq)]
pub struct Dica {
    nome: SharedString,
    atalho: Option<SharedString>,
    desdobra: Desdobra,
}

struct OutraAcabouDeFechar;

impl Global for OutraAcabouDeFechar {}

impl Dica {
    pub fn nova(nome: impl Into<SharedString>) -> Self {
        Self {
            nome: nome.into(),
            atalho: None,
            desdobra: Desdobra::pronta(),
        }
    }

    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self {
        self.atalho = Some(atalho.into());
        self
    }

    pub fn ao_passar(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        move |janela, cx| {
            let desdobra = Desdobra::da_mao(janela, cx);
            let dica = cx.new(|_| Self {
                desdobra,
                ..self.clone()
            });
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
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.desdobra.acompanhar(1, janela, cx);
        balao(self.nome.clone(), self.atalho.clone(), self.desdobra, cx)
    }
}

pub(crate) fn balao(
    nome: SharedString,
    atalho: Option<SharedString>,
    desdobra: Desdobra,
    cx: &App,
) -> Div {
    let tema = cx.tema();
    let folha = Folha {
        raio: raio::CONTROLE,
        fundo: tema.fundo.inverso,
        borda: None,
    };
    let conteudo = com_estilo(div(), texto::ROTULO_PEQUENO)
        .flex()
        .items_center()
        .gap(px(espaco::E8))
        .text_color(tinta(tema.texto.inverso))
        .whitespace_nowrap()
        .child(nome)
        .children(atalho);
    desdobra
        .abrir(folha, cx)
        .flex()
        .items_center()
        .h(px(altura::CONTROLE))
        .px(px(espaco::E8))
        .child(surgir(conteudo, desdobra.chegada_da_linha(0, agora(cx))))
}
