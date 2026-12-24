use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{radius, space, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::color_copy::{Copia, copiar, resposta};
use crate::control::{Peca, Uso, parte};
use crate::size;

#[derive(IntoElement)]
pub struct Propriedade {
    id: ElementId,
    nome: SharedString,
    valor: SharedString,
}

impl Propriedade {
    pub fn nova(
        id: impl Into<ElementId>,
        nome: impl Into<SharedString>,
        valor: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            valor: valor.into(),
        }
    }
}

impl RenderOnce for Propriedade {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let copia = Copia::da(parte(&self.id, "copia"), janela, cx);
        let resposta = resposta(&copia, tema.accent_text, janela, cx);
        let valor = self.valor.clone();
        let botao = Peca::nova(
            self.id,
            Role::Button,
            format!("Copiar {}", self.nome),
            radius::CELL,
        )
        .montar(div(), &Uso::Livre, janela, cx)
        .aria_value(self.valor.clone())
        .flex()
        .items_center()
        .min_w_0()
        .h_full()
        .px(px(space::S4))
        .mr(px(-space::S4))
        .rounded(px(radius::CELL))
        .hover(|peca| peca.bg(tinta(tema.background.control)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(tinta(tema.text.strong))
                .child(self.valor),
        )
        .on_click(move |_, _, cx| copiar(&copia, &valor, cx))
        .children(resposta);
        com_estilo(div(), text::BODY_MEDIUM)
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(space::S8))
            .h(px(size::ALTURA_DA_PROPRIEDADE))
            .child(
                div()
                    .flex_none()
                    .text_color(tinta(tema.text.weak))
                    .child(self.nome),
            )
            .child(botao)
    }
}
