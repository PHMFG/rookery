use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Styled, Window, px, size,
};

const SUBIDA: f32 = 4.0;

pub(crate) fn surgir<E: Styled>(peca: E, andado: f32) -> E {
    if andado >= 1.0 {
        peca
    } else {
        peca.relative()
            .top(px(SUBIDA * (1.0 - andado)))
            .opacity(andado)
    }
}

pub(crate) struct Tardio {
    conteudo: AnyElement,
    chegou: bool,
}

impl Tardio {
    pub fn novo(conteudo: impl IntoElement, chegou: bool) -> Self {
        Self {
            conteudo: conteudo.into_any_element(),
            chegou,
        }
    }
}

impl Element for Tardio {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        janela: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.conteudo.request_layout(janela, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        _area: Bounds<Pixels>,
        _pedido: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        self.conteudo.prepaint(janela, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _pedido: &mut (),
        _preparo: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        let nada = ContentMask {
            bounds: Bounds::new(area.origin, size(px(0.0), px(0.0))),
        };
        let mascara = (!self.chegou).then_some(nada);
        janela.with_content_mask(mascara, |janela| self.conteudo.paint(janela, cx));
    }
}
