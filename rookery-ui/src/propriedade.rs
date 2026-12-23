use gpui::{
    App, ClipboardItem, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Task, Window, div, px,
};
use rookery_tokens::{espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::camada::{Camada, Posicao, suspender};
use crate::dica::balao;
use crate::medida;
use crate::peca::{Peca, Uso, parte};

#[derive(IntoElement)]
pub struct Propriedade {
    id: ElementId,
    nome: SharedString,
    valor: SharedString,
}

enum Copia {
    Nenhuma,
    Feita { _some: Task<()> },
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

fn copiar(copia: &Entity<Copia>, valor: &SharedString, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(valor.to_string()));
    copia.update(cx, |copia, cx| {
        let some = cx.spawn(async move |copia, cx| {
            cx.background_executor().timer(medida::COPIADO).await;
            let _peca_saiu = copia.update(cx, |copia, cx| {
                *copia = Copia::Nenhuma;
                cx.notify();
            });
        });
        *copia = Copia::Feita { _some: some };
        cx.notify();
    });
}

impl RenderOnce for Propriedade {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let copia = janela.use_keyed_state(parte(&self.id, "copia"), cx, |_, _| Copia::Nenhuma);
        let copiado = matches!(copia.read(cx), Copia::Feita { .. });
        let valor = self.valor.clone();
        let botao = Peca::nova(
            self.id,
            Role::Button,
            format!("Copiar {}", self.nome),
            raio::CELULA,
        )
        .montar(div(), &Uso::Livre, janela, cx)
        .aria_value(self.valor.clone())
        .flex()
        .items_center()
        .min_w_0()
        .h_full()
        .px(px(espaco::E4))
        .mr(px(-espaco::E4))
        .rounded(px(raio::CELULA))
        .hover(|peca| peca.bg(tinta(tema.fundo.controle)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(tinta(tema.texto.forte))
                .child(self.valor),
        )
        .on_click(move |_, _, cx| copiar(&copia, &valor, cx))
        .children(copiado.then(|| {
            suspender(
                balao("Copiado".into(), None, cx),
                Posicao::Abaixo,
                Camada::Aviso,
            )
        }));
        com_estilo(div(), texto::CORPO_MEDIO)
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(espaco::E8))
            .h(px(medida::ALTURA_DA_PROPRIEDADE))
            .child(
                div()
                    .flex_none()
                    .text_color(tinta(tema.texto.fraco))
                    .child(self.nome),
            )
            .child(botao)
    }
}
