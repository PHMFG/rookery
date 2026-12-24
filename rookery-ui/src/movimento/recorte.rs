use std::panic::Location;
use std::rc::Rc;

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Recorte {
    partes: Option<Rc<[Bounds<Pixels>]>>,
}

impl Recorte {
    pub fn inteiro() -> Self {
        Self::default()
    }

    pub fn em_partes(partes: impl IntoIterator<Item = Bounds<Pixels>>) -> Self {
        Self {
            partes: Some(partes.into_iter().collect()),
        }
    }

    pub fn pintar(
        &self,
        area: Bounds<Pixels>,
        janela: &mut Window,
        mut pintar: impl FnMut(&mut Window),
    ) {
        let Some(partes) = &self.partes else {
            return pintar(janela);
        };
        for bounds in partes.iter().filter(|parte| parte.intersects(&area)) {
            let mascara = ContentMask { bounds: *bounds };
            janela.with_content_mask(Some(mascara), &mut pintar);
        }
    }

    pub fn em<P: IntoElement>(&self, peca: P) -> Recortado<P::Element> {
        Recortado {
            peca: peca.into_element(),
            recorte: self.clone(),
        }
    }
}

pub(crate) struct Recortado<E: Element> {
    peca: E,
    recorte: Recorte,
}

impl<E: Element> Element for Recortado<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.peca.id()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.peca.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspetor: Option<&InspectorElementId>,
        janela: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.peca.request_layout(id, inspetor, janela, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspetor: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        pedido: &mut Self::RequestLayoutState,
        janela: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.peca.prepaint(id, inspetor, area, pedido, janela, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspetor: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        pedido: &mut Self::RequestLayoutState,
        preparo: &mut Self::PrepaintState,
        janela: &mut Window,
        cx: &mut App,
    ) {
        let peca = &mut self.peca;
        self.recorte.pintar(area, janela, |janela| {
            peca.paint(id, inspetor, area, pedido, preparo, janela, cx);
        });
    }
}
