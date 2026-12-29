use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Styled, Window, px, size,
};

use crate::scale::scaled;

const RISE: f32 = 4.0;

pub(crate) fn fade_in<E: Styled>(element: E, progress: f32) -> E {
    if progress >= 1.0 {
        element
    } else {
        element
            .relative()
            .top(scaled(RISE * (1.0 - progress)))
            .opacity(progress)
    }
}

pub(crate) struct Delayed {
    content: AnyElement,
    arrived: bool,
}

impl Delayed {
    pub fn new(content: impl IntoElement, arrived: bool) -> Self {
        Self {
            content: content.into_any_element(),
            arrived,
        }
    }
}

impl Element for Delayed {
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
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _area: Bounds<Pixels>,
        _request: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _request: &mut (),
        _preload: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let nothing = ContentMask {
            bounds: Bounds::new(area.origin, size(px(0.0), px(0.0))),
        };
        let mask = (!self.arrived).then_some(nothing);
        window.with_content_mask(mask, |window| self.content.paint(window, cx));
    }
}
