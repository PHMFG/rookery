use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window,
};

type Desvio = Box<dyn FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> Point<Pixels>>;

pub(crate) struct Deslocar {
    conteudo: AnyElement,
    desvio: Option<Desvio>,
}

impl Deslocar {
    pub fn novo(
        conteudo: impl IntoElement,
        desvio: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> Point<Pixels> + 'static,
    ) -> Self {
        Self {
            conteudo: conteudo.into_any_element(),
            desvio: Some(Box::new(desvio)),
        }
    }
}

impl Element for Deslocar {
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
        area: Bounds<Pixels>,
        _pedido: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        let desvio = self
            .desvio
            .take()
            .map(|desvio| desvio(area, janela, cx))
            .unwrap_or_default();
        janela.with_element_offset(desvio, |janela| self.conteudo.prepaint(janela, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        _area: Bounds<Pixels>,
        _pedido: &mut (),
        _preparo: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        self.conteudo.paint(janela, cx);
    }
}
