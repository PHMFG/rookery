use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled,
    Window, div, px,
};
use rookery_tokens::{espaco, raio, traco};

use crate::aparencia::{ComTema, tinta};
use crate::medida;

#[derive(IntoElement, Default)]
pub struct SuperficieFlutuante {
    conteudo: Vec<AnyElement>,
}

impl SuperficieFlutuante {
    pub fn nova() -> Self {
        Self::default()
    }
}

impl ParentElement for SuperficieFlutuante {
    fn extend(&mut self, elementos: impl IntoIterator<Item = AnyElement>) {
        self.conteudo.extend(elementos);
    }
}

impl RenderOnce for SuperficieFlutuante {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        superficie(cx)
            .min_w(px(medida::FLUTUANTE_MINIMA))
            .max_w(px(medida::FLUTUANTE_MAXIMA))
            .children(self.conteudo)
    }
}

pub(crate) fn superficie(cx: &App) -> Div {
    let tema = cx.tema();
    div()
        .occlude()
        .flex()
        .flex_col()
        .p(px(espaco::E4))
        .rounded(px(raio::FLUTUANTE))
        .bg(tinta(tema.fundo.flutuante))
        .border(px(traco::FINO))
        .border_color(tinta(tema.borda.sutil))
        .shadow(medida::flutua())
}
