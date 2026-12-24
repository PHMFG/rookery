use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Point, Window,
};

type Offset = Box<dyn FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> Point<Pixels>>;

pub(crate) struct Shift {
    content: AnyElement,
    offset: Option<Offset>,
}

impl Shift {
    pub fn new(
        content: impl IntoElement,
        offset: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> Point<Pixels> + 'static,
    ) -> Self {
        Self {
            content: content.into_any_element(),
            offset: Some(Box::new(offset)),
        }
    }
}

impl Element for Shift {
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
        area: Bounds<Pixels>,
        _request: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let offset = self
            .offset
            .take()
            .map(|offset| offset(area, window, cx))
            .unwrap_or_default();
        window.with_element_offset(offset, |window| self.content.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _area: Bounds<Pixels>,
        _request: &mut (),
        _preload: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
    }
}
