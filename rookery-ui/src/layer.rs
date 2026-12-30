use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Edges, Element, ElementId,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Point, Position, Size,
    Style, Window, point, px, size,
};
use rookery_tokens::space;

use crate::appearance::{StagePart, stage_part};
use crate::scale::UiScale;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Collapsed = 1,
    Dialog = 2,
    PopupMenu = 3,
    Notice = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Placement {
    Below,
    BelowSameWidth,
    Beside,
    Point(Point<Pixels>),
    Around(f32),
    AtBottom { descent: f32 },
    WholeWindow,
}

pub(crate) struct Suspended {
    content: Option<AnyElement>,
    position: Placement,
    layer: Option<Layer>,
}

pub(crate) fn suspend(content: impl IntoElement, position: Placement, layer: Layer) -> Suspended {
    Suspended {
        content: Some(content.into_any_element()),
        position,
        layer: Some(layer),
    }
}

pub(crate) fn land(content: impl IntoElement, position: Placement) -> Suspended {
    Suspended {
        content: Some(content.into_any_element()),
        position,
        layer: None,
    }
}

impl Placement {
    fn space(
        self,
        target: Bounds<Pixels>,
        screen: Size<Pixels>,
        scale: UiScale,
    ) -> Size<AvailableSpace> {
        match self {
            Self::WholeWindow => screen.map(AvailableSpace::Definite),
            Self::Around(outset) => target
                .dilate(scale.draw(outset))
                .size
                .map(AvailableSpace::Definite),
            Self::AtBottom { .. } => size(
                AvailableSpace::Definite(target.size.width - scale.draw(2.0 * space::S16)),
                AvailableSpace::MaxContent,
            ),
            Self::BelowSameWidth => size(
                AvailableSpace::Definite(target.size.width),
                AvailableSpace::MaxContent,
            ),
            Self::Below | Self::Beside | Self::Point(_) => {
                size(AvailableSpace::MaxContent, AvailableSpace::MaxContent)
            }
        }
    }

    fn origin(
        self,
        target: Bounds<Pixels>,
        size: Size<Pixels>,
        screen: Size<Pixels>,
        scale: UiScale,
    ) -> Point<Pixels> {
        let (gap, margin) = (scale.draw(space::S4), scale.draw(space::S8));
        let origin = match self {
            Self::WholeWindow => return Point::default(),
            Self::Around(outset) => return target.dilate(scale.draw(outset)).origin,
            Self::AtBottom { descent } => {
                return point(
                    (target.center().x - size.width / 2.0).round(),
                    target.bottom() - scale.draw(space::S16) - size.height + scale.draw(descent),
                );
            }
            Self::Below | Self::BelowSameWidth => point(
                target.left(),
                side_that_fits(
                    target.bottom() + gap,
                    target.top() - gap - size.height,
                    size.height,
                    screen.height - margin,
                    margin,
                ),
            ),
            Self::Beside => point(
                side_that_fits(
                    target.right() + gap,
                    target.left() - gap - size.width,
                    size.width,
                    screen.width - margin,
                    margin,
                ),
                target.top() - gap,
            ),
            Self::Point(anchor_point) => anchor_point,
        };
        point(
            inside(origin.x, size.width, screen.width, margin),
            inside(origin.y, size.height, screen.height, margin),
        )
    }

    fn mask(self, target: Bounds<Pixels>) -> Option<ContentMask<Pixels>> {
        match self {
            Self::AtBottom { descent } if descent != 0.0 => Some(ContentMask { bounds: target }),
            _ => None,
        }
    }
}

fn side_that_fits(
    first: Pixels,
    opposite: Pixels,
    size: Pixels,
    end: Pixels,
    start: Pixels,
) -> Pixels {
    if first + size > end && opposite >= start {
        opposite
    } else {
        first
    }
}

pub(crate) fn room_beside(target: Bounds<Pixels>, screen: Size<Pixels>, scale: UiScale) -> Pixels {
    let above = target.top();
    let below = screen.height - target.bottom();
    above.max(below) - scale.draw(space::S4 + space::S8)
}

fn inside(start: Pixels, size: Pixels, limit: Pixels, margin: Pixels) -> Pixels {
    start.min(limit - margin - size).max(margin).round()
}

impl Element for Suspended {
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
        let style = Style {
            position: Position::Absolute,
            inset: Edges::all(px(0.0).into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        target: Bounds<Pixels>,
        _request: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(mut content) = self
            .content
            .take()
            .filter(|_| stage_part(cx) != Some(StagePart::Ghost))
        else {
            return;
        };
        let (screen, scale) = (window.viewport_size(), UiScale::of(window));
        let space = self.position.space(target, screen, scale);
        let size = content.layout_as_root(space, window, cx);
        let origin = self.position.origin(target, size, screen, scale);
        let Some(layer) = self.layer else {
            content.prepaint_at(origin, window, cx);
            self.content = Some(content);
            return;
        };
        let mask = self.position.mask(target);
        window.defer_draw(content, origin, layer as usize, mask);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _target: Bounds<Pixels>,
        _request: &mut (),
        _preload: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(content) = &mut self.content {
            content.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Size<Pixels> = Size {
        width: px(400.0),
        height: px(300.0),
    };

    fn button(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(28.0), px(28.0)))
    }

    fn menu() -> Size<Pixels> {
        size(px(180.0), px(100.0))
    }

    #[test]
    fn opens_four_below_the_button() {
        let origin =
            Placement::Below.origin(button(20.0, 20.0), menu(), SCREEN, UiScale::default());
        assert_eq!(origin, point(px(20.0), px(52.0)));
    }

    #[test]
    fn flips_upward_when_it_does_not_fit_below() {
        let origin =
            Placement::Below.origin(button(20.0, 250.0), menu(), SCREEN, UiScale::default());
        assert_eq!(origin, point(px(20.0), px(146.0)));
    }

    #[test]
    fn submenu_flips_to_the_left_at_the_edge() {
        let origin =
            Placement::Beside.origin(button(360.0, 20.0), menu(), SCREEN, UiScale::default());
        assert_eq!(origin.x, px(176.0));
    }

    #[test]
    fn at_the_bottom_it_sits_centered_sixteen_from_the_edge() {
        let panel = Bounds::new(point(px(100.0), px(0.0)), size(px(300.0), px(200.0)));
        let at = |descent| {
            Placement::AtBottom { descent }.origin(panel, menu(), SCREEN, UiScale::default())
        };
        assert_eq!(at(0.0), point(px(160.0), px(84.0)));
        assert_eq!(at(60.0), point(px(160.0), px(144.0)));
        assert!(Placement::AtBottom { descent: 0.0 }.mask(panel).is_none());
        assert!(Placement::AtBottom { descent: 9.0 }.mask(panel).is_some());
    }

    #[test]
    fn never_leaves_the_window() {
        let anchor_point = Placement::Point(point(px(390.0), px(290.0)));
        let origin = anchor_point.origin(button(0.0, 0.0), menu(), SCREEN, UiScale::default());
        assert_eq!(origin, point(px(212.0), px(192.0)));
    }
}
