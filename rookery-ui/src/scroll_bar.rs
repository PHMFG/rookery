use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::{ActionData, Orientation};
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, App, Bounds, Context, Div, ElementId, Entity, Hitbox, HitboxBehavior,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, Stateful, StatefulInteractiveElement,
    Styled, Task, Window, canvas, div, point, px, size,
};
use rookery_tokens::{radius, space};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::motion::painting::paint_plain;
use crate::scale::{UiScale, scaled};

const IDLE_WIDTH: f32 = 4.0;
const HOVER_WIDTH: f32 = 8.0;
const SLACK: f32 = space::S2;
pub(crate) const WIDTH: f32 = HOVER_WIDTH + 2.0 * SLACK;
const MIN_THUMB: f32 = 24.0;
const HIDE_AFTER: Duration = Duration::from_millis(1000);

type OnScroll = Rc<dyn Fn(f64, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollMetrics {
    pub position: f64,
    pub visible: f64,
    pub total: f64,
}

impl ScrollMetrics {
    fn max_position(self) -> f64 {
        (self.total - self.visible).max(0.0)
    }

    fn thumb(self, track: f32) -> (f32, f32) {
        let part = (self.visible / self.total.max(1.0)) as f32;
        let size = (track * part).max(MIN_THUMB).min(track);
        let progress =
            (self.position / self.max_position().max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
        ((track - size) * progress, size)
    }

    fn position_for_thumb(self, top: f32, track: f32) -> f64 {
        let (_, size) = self.thumb(track);
        let route = (track - size).max(1.0);
        f64::from((top / route).clamp(0.0, 1.0)) * self.max_position()
    }
}

#[derive(Default)]
struct ScrollBarState {
    position: Option<f64>,
    recently_moved: Option<Task<()>>,
    grab_offset: Option<Pixels>,
    hovered: bool,
}

impl ScrollBarState {
    fn follow(&mut self, position: f64, cx: &mut Context<Self>) {
        if self.position.is_some_and(|before| before != position) {
            self.recently_moved = Some(cx.spawn(async move |bar, cx| {
                cx.background_executor().timer(HIDE_AFTER).await;
                let _control_gone = bar.update(cx, |bar, cx| {
                    bar.recently_moved = None;
                    cx.notify();
                });
            }));
        }
        self.position = Some(position);
    }

    fn is_visible(&self) -> bool {
        self.recently_moved.is_some() || self.grab_offset.is_some() || self.hovered
    }
}

#[derive(Clone)]
enum Source {
    Metrics(ScrollMetrics),
    Handle(ScrollHandle),
}

impl Source {
    fn read(&self) -> ScrollMetrics {
        match self {
            Self::Metrics(scroll) => *scroll,
            Self::Handle(handle) => {
                let visible = f64::from(f32::from(handle.bounds().size.height));
                ScrollMetrics {
                    position: f64::from(-f32::from(handle.offset().y)),
                    visible,
                    total: visible + f64::from(f32::from(handle.max_offset().y)),
                }
            }
        }
    }
}

#[derive(IntoElement)]
pub struct ScrollBar {
    id: ElementId,
    source: Source,
    on_scroll: Option<OnScroll>,
    silent: bool,
}

impl ScrollBar {
    pub fn new(id: impl Into<ElementId>, scroll: ScrollMetrics) -> Self {
        Self {
            id: id.into(),
            source: Source::Metrics(scroll),
            on_scroll: None,
            silent: false,
        }
    }

    pub fn from_handle(id: impl Into<ElementId>, handle: &ScrollHandle) -> Self {
        let scroll = handle.clone();
        Self {
            id: id.into(),
            source: Source::Handle(handle.clone()),
            on_scroll: None,
            silent: false,
        }
        .on_scroll(move |position, window, _| {
            scroll.set_offset(point(scroll.offset().x, px(-position as f32)));
            window.refresh();
        })
    }

    pub(crate) fn silent(mut self) -> Self {
        self.silent = true;
        self
    }

    pub fn on_scroll(mut self, action: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_scroll = Some(Rc::new(action));
        self
    }
}

struct Drawing {
    scroll: ScrollMetrics,
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    target: Hitbox,
}

fn measure(
    area: Bounds<Pixels>,
    scroll: ScrollMetrics,
    bar: &Entity<ScrollBarState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Drawing> {
    let scale = UiScale::of(window);
    let track = area.dilate(scale.draw(-SLACK));
    if scroll.max_position() < 1.0 || track.size.height <= px(0.0) {
        return None;
    }
    let always_visible = !cx.should_auto_hide_scrollbars();
    let (in_view, is_wide) = bar.update(cx, |bar, cx| {
        bar.follow(scroll.position, cx);
        (
            always_visible || bar.is_visible(),
            bar.hovered || bar.grab_offset.is_some(),
        )
    });
    if !in_view {
        return None;
    }
    let width = scale.draw(if is_wide { HOVER_WIDTH } else { IDLE_WIDTH });
    let (top, thumb_length) = scroll.thumb(scale.points(track.size.height));
    let thumb = Bounds::new(
        point(track.right() - width, track.top() + scale.draw(top)),
        size(width, scale.draw(thumb_length)),
    );
    let target = window.insert_hitbox(area, HitboxBehavior::BlockMouseExceptScroll);
    Some(Drawing {
        scroll,
        track,
        thumb,
        target,
    })
}

impl Drawing {
    fn position_at(&self, y: Pixels, grab_offset: Pixels, scale: UiScale) -> f64 {
        self.scroll.position_for_thumb(
            scale.points(y - grab_offset - self.track.top()),
            scale.points(self.track.size.height),
        )
    }

    fn listen(self, bar: Entity<ScrollBarState>, action: OnScroll, window: &mut Window, cx: &App) {
        let drawing = Rc::new(self);
        let grab_offset = bar.read(cx).grab_offset;
        let hovered = bar.read(cx).hovered;
        let (for_press, bar_clone, on_press) =
            (Rc::clone(&drawing), bar.clone(), Rc::clone(&action));
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            let in_sidebar =
                event.button == MouseButton::Left && for_press.target.is_hovered(window);
            if !phase.bubble() || !in_sidebar {
                return;
            }
            let on_thumb = for_press.thumb.contains(&event.position);
            let grab_offset = if on_thumb {
                event.position.y - for_press.thumb.top()
            } else {
                for_press.thumb.size.height / 2.0
            };
            bar_clone.update(cx, |bar, cx| {
                bar.grab_offset = Some(grab_offset);
                cx.notify();
            });
            if !on_thumb {
                on_press(
                    for_press.position_at(event.position.y, grab_offset, UiScale::of(window)),
                    window,
                    cx,
                );
            }
            window.prevent_default();
            cx.stop_propagation();
        });
        let (for_press, bar_clone) = (Rc::clone(&drawing), bar.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            if let Some(grab_offset) = grab_offset
                && event.pressed_button == Some(MouseButton::Left)
            {
                action(
                    for_press.position_at(event.position.y, grab_offset, UiScale::of(window)),
                    window,
                    cx,
                );
            }
            let now = for_press.target.is_hovered(window);
            if now != hovered {
                bar_clone.update(cx, |bar, cx| {
                    bar.hovered = now;
                    cx.notify();
                });
            }
        });
        if grab_offset.is_some() {
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.capture() {
                    bar.update(cx, |bar, cx| {
                        bar.grab_offset = None;
                        cx.notify();
                    });
                }
            });
        }
    }
}

fn with_accessibility(
    element: Stateful<Div>,
    scroll: ScrollMetrics,
    action: Option<OnScroll>,
) -> Stateful<Div> {
    element
        .role(Role::ScrollBar)
        .aria_label("Scroll")
        .aria_orientation(Orientation::Vertical)
        .aria_numeric_value(scroll.position)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(scroll.max_position())
        .when_some(action, |element, action| {
            element.on_a11y_action(AccessibleAction::SetValue, move |value, window, cx| {
                if let Some(ActionData::NumericValue(value)) = value {
                    action(value.clamp(0.0, scroll.max_position()), window, cx);
                }
            })
        })
}

impl RenderOnce for ScrollBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bar =
            window.use_keyed_state(part(&self.id, "bar"), cx, |_, _| ScrollBarState::default());
        let (source, action) = (self.source.clone(), self.on_scroll.clone());
        let bar_clone = bar.clone();
        let drawing = canvas(
            move |area, window, cx| measure(area, source.read(), &bar_clone, window, cx),
            move |_, drawing, window, cx| {
                let Some(drawing) = drawing else {
                    return;
                };
                let color = cx.theme().border.strong;
                paint_plain(drawing.thumb, radius::CELL, color, window);
                if let Some(action) = action {
                    drawing.listen(bar, action, window, cx);
                }
            },
        );
        let scroll = self.source.read();
        let element = div()
            .id(self.id)
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(scaled(WIDTH))
            .child(drawing.size_full());
        if self.silent || scroll.max_position() < 1.0 {
            return element;
        }
        with_accessibility(element, scroll, self.on_scroll)
    }
}

pub(crate) fn scroll_handle(id: ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle {
    window
        .use_keyed_state(id, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG_LIST: ScrollMetrics = ScrollMetrics {
        position: 0.0,
        visible: 100.0,
        total: 1000.0,
    };

    #[test]
    fn thumb_shows_the_visible_share_and_the_position() {
        assert_eq!(LONG_LIST.thumb(400.0), (0.0, 40.0));
        let at_end = ScrollMetrics {
            position: 900.0,
            ..LONG_LIST
        };
        assert_eq!(at_end.thumb(400.0), (360.0, 40.0));
    }

    #[test]
    fn huge_list_still_has_a_thumb_big_enough_to_grab() {
        let huge = ScrollMetrics {
            position: 2_500_000.0,
            visible: 700.0,
            total: 5_000_000.0,
        };
        let (top, size) = huge.thumb(700.0);
        assert_eq!(size, MIN_THUMB);
        assert!((top - 338.0).abs() < 0.5);
    }

    #[test]
    fn dragging_the_thumb_leads_to_the_same_place() {
        let scroll = ScrollMetrics {
            position: 450.0,
            ..LONG_LIST
        };
        let (top, _) = scroll.thumb(400.0);
        assert!((scroll.position_for_thumb(top, 400.0) - 450.0).abs() < 0.01);
        assert_eq!(scroll.position_for_thumb(-50.0, 400.0), 0.0);
        assert_eq!(scroll.position_for_thumb(9999.0, 400.0), 900.0);
    }
}
