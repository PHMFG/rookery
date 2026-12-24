use std::panic::Location;
use std::rc::Rc;

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Clip {
    parts: Option<Rc<[Bounds<Pixels>]>>,
}

impl Clip {
    pub fn whole() -> Self {
        Self::default()
    }

    pub fn from_parts(parts: impl IntoIterator<Item = Bounds<Pixels>>) -> Self {
        Self {
            parts: Some(parts.into_iter().collect()),
        }
    }

    pub fn paint(
        &self,
        area: Bounds<Pixels>,
        window: &mut Window,
        mut paint: impl FnMut(&mut Window),
    ) {
        let Some(parts) = &self.parts else {
            return paint(window);
        };
        for bounds in parts.iter().filter(|part| part.intersects(&area)) {
            let mask = ContentMask { bounds: *bounds };
            window.with_content_mask(Some(mask), &mut paint);
        }
    }

    pub fn at<P: IntoElement>(&self, element: P) -> Clipped<P::Element> {
        Clipped {
            element: element.into_element(),
            clip: self.clone(),
        }
    }
}

pub(crate) struct Clipped<E: Element> {
    element: E,
    clip: Clip,
}

impl<E: Element> Element for Clipped<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.element.id()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.element.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.element.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.element
            .prepaint(id, inspector, area, request, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        preload: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let element = &mut self.element;
        self.clip.paint(area, window, |window| {
            element.paint(id, inspector, area, request, preload, window, cx);
        });
    }
}
