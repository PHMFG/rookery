use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, canvas, div, px,
};
use rookery_tokens::{curve, duration, front, space, text};

use crate::appearance::{ThemeExt, to_hsla};
use crate::label::Label;
use crate::motion::bands::GridCell;
use crate::motion::clock::{birth, now, on_beat};
use crate::motion::front::{Advance, Side};
use crate::motion::painting::{grid_of, paint_cells};
use crate::motion::playback::Timeline;
use crate::scale::{UiScale, scaled};

#[derive(IntoElement)]
pub struct Reveal {
    id: ElementId,
    drawing: AnyElement,
    phrase: SharedString,
    head: Side,
}

impl Reveal {
    pub fn new(
        id: impl Into<ElementId>,
        drawing: impl IntoElement,
        phrase: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            drawing: drawing.into_any_element(),
            phrase: phrase.into(),
            head: Side::Up,
        }
    }

    pub fn head(mut self, side: Side) -> Self {
        self.head = side;
        self
    }
}

impl RenderOnce for Reveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let born_at = birth(self.id, window, cx);
        let timeline = born_at.map(|born_at| Timeline::new(duration::BRAND, born_at));
        let head = self.head;
        let veil = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let now = now(cx);
                let Some(timeline) = timeline.filter(|timeline| !timeline.finished(now)) else {
                    return;
                };
                let progress = timeline.progress(curve::S, now);
                let opened = Advance::from_side(head, front::MEDIUM, progress)
                    .on_grid(grid_of(area, UiScale::of(window)));
                paint_cells(
                    area,
                    0.0,
                    theme.accent,
                    |cell: GridCell| !opened(cell),
                    window,
                );
                on_beat(timeline.next_tick(now), window, cx);
            },
        );
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .gap(scaled(space::S32))
            .p(scaled(space::S32))
            .bg(to_hsla(theme.accent))
            .child(
                div()
                    .relative()
                    .child(self.drawing)
                    .child(veil.absolute().inset(px(0.0))),
            )
            .child(Label::new(self.phrase, text::BRAND_MEDIUM).color(theme.on_accent))
    }
}
