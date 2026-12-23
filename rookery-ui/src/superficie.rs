use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Styled, Window, px,
};

use crate::desdobra::{Desdobra, superficie};
use crate::medida;
use crate::movimento::compasso::agora;
use crate::movimento::entrada::Tardio;

#[derive(IntoElement, Default)]
pub struct SuperficieFlutuante {
    conteudo: Vec<AnyElement>,
    id: Option<ElementId>,
}

impl SuperficieFlutuante {
    pub fn nova() -> Self {
        Self::default()
    }

    pub fn desdobrar(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl ParentElement for SuperficieFlutuante {
    fn extend(&mut self, elementos: impl IntoIterator<Item = AnyElement>) {
        self.conteudo.extend(elementos);
    }
}

impl RenderOnce for SuperficieFlutuante {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let desdobra = match self.id {
            Some(id) => *janela
                .use_keyed_state(id, cx, |janela, cx| Desdobra::da_mao(janela, cx))
                .read(cx),
            None => Desdobra::pronta(),
        };
        desdobra.acompanhar(self.conteudo.len(), janela, cx);
        let agora = agora(cx);
        superficie(desdobra, cx)
            .min_w(px(medida::FLUTUANTE_MINIMA))
            .max_w(px(medida::FLUTUANTE_MAXIMA))
            .children(
                self.conteudo
                    .into_iter()
                    .enumerate()
                    .map(|(indice, linha)| {
                        Tardio::novo(linha, desdobra.chegada_da_linha(indice, agora) > 0.0)
                    }),
            )
    }
}
