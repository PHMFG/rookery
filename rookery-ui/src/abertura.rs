use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, canvas, div, px,
};
use rookery_tokens::{curva, espaco, frente, tempo, texto};

use crate::aparencia::{ComTema, tinta};
use crate::movimento::compasso::{agora, na_batida, nascimento};
use crate::movimento::faixas::Celula;
use crate::movimento::frente::{Avanco, Lado};
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::{grade_de, pintar_celulas};
use crate::texto::Texto;

#[derive(IntoElement)]
pub struct Abertura {
    id: ElementId,
    desenho: AnyElement,
    frase: SharedString,
    cabeca: Lado,
}

impl Abertura {
    pub fn nova(
        id: impl Into<ElementId>,
        desenho: impl IntoElement,
        frase: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            desenho: desenho.into_any_element(),
            frase: frase.into(),
            cabeca: Lado::Cima,
        }
    }

    pub fn cabeca(mut self, lado: Lado) -> Self {
        self.cabeca = lado;
        self
    }
}

impl RenderOnce for Abertura {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let nasceu = nascimento(self.id, janela, cx);
        let marcha = nasceu.map(|nasceu| Marcha::nova(tempo::MARCA, nasceu));
        let cabeca = self.cabeca;
        let cobertura = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let agora = agora(cx);
                let Some(marcha) = marcha.filter(|marcha| !marcha.acabou(agora)) else {
                    return;
                };
                let andado = marcha.andado(curva::S, agora);
                let abriu = Avanco::do_lado(cabeca, frente::MEDIA, andado).na(grade_de(area));
                pintar_celulas(
                    area,
                    0.0,
                    tema.acento,
                    |celula: Celula| !abriu(celula),
                    janela,
                );
                na_batida(marcha.proxima(agora), janela, cx);
            },
        );
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .gap(px(espaco::E32))
            .p(px(espaco::E32))
            .bg(tinta(tema.acento))
            .child(
                div()
                    .relative()
                    .child(self.desenho)
                    .child(cobertura.absolute().inset(px(0.0))),
            )
            .child(Texto::novo(self.frase, texto::MARCA_MEDIA).cor(tema.sobre_acento))
    }
}
