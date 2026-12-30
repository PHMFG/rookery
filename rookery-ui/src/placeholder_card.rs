use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Bounds, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Task, Window,
    canvas, div, point, px, size,
};
use rookery_tokens::{Color, curve, duration, front, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla};
use crate::control::part;
use crate::label::Label;
use crate::motion::bands::GridCell;
use crate::motion::clock::{still, waiting};
use crate::motion::curve::progress;
use crate::motion::front::in_band;
use crate::motion::painting::{paint_cells, paint_plain};
use crate::motion::playback::{beats, lap};
use crate::scale::{UiScale, scaled};
use crate::tile_layout::TileLayout;

const BEFORE_SHOWING: Duration = Duration::from_millis(500);
const BEFORE_EXPLAINING: Duration = Duration::from_secs(5);
const SQUARES: [f32; 1] = [1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Patience {
    Short,
    Show,
    Explain,
}

pub(crate) struct Delay {
    patience: Patience,
    _clock: Task<()>,
}

impl Delay {
    fn new(cx: &mut Context<Self>) -> Self {
        let clock = cx.spawn(async move |delay, cx| {
            for (wait, patience) in [
                (BEFORE_SHOWING, Patience::Show),
                (
                    BEFORE_EXPLAINING.saturating_sub(BEFORE_SHOWING),
                    Patience::Explain,
                ),
            ] {
                cx.background_executor().timer(wait).await;
                let element_gone = delay
                    .update(cx, |delay: &mut Self, cx| {
                        delay.patience = patience;
                        cx.notify();
                    })
                    .is_err();
                if element_gone {
                    return;
                }
            }
        });
        Self {
            patience: Patience::Short,
            _clock: clock,
        }
    }

    pub fn of(id: ElementId, window: &mut Window, cx: &mut App) -> Patience {
        let delay: Entity<Self> = window.use_keyed_state(id, cx, |_, cx| Self::new(cx));
        let patience = delay.read(cx).patience;
        if still(cx) && patience >= Patience::Show {
            Patience::Explain
        } else {
            patience
        }
    }
}

fn middle_of_band(elapsed: Duration, cells: f32) -> f32 {
    let beat = lap(elapsed, duration::WAIT);
    let progress = progress(curve::S, beat as f32 / beats(duration::WAIT) as f32);
    progress * (cells + 2.0 * front::MEDIUM) - front::MEDIUM
}

pub(crate) fn paint_breathing(
    area: Bounds<Pixels>,
    radius: f32,
    [plain, band]: [Color; 2],
    elapsed: Option<Duration>,
    window: &mut Window,
) {
    paint_plain(area, radius, plain, window);
    let Some(elapsed) = elapsed else {
        return;
    };
    let stage = window.content_mask().bounds;
    let scale = UiScale::of(window);
    let middle = middle_of_band(elapsed, scale.cells(stage.size.width));
    let indent = scale.cells(area.left() - stage.left());
    let lit = |cell: GridCell| {
        let distance = indent + cell.column as f32 + 0.5 - middle;
        in_band(distance, cell, front::MEDIUM)
    };
    paint_cells(area, radius, band, lit, window);
}

#[derive(IntoElement)]
pub struct PlaceholderCard {
    id: ElementId,
    height: f32,
    phrase: Option<SharedString>,
}

impl PlaceholderCard {
    pub fn new(id: impl Into<ElementId>, height: f32) -> Self {
        Self {
            id: id.into(),
            height,
            phrase: None,
        }
    }

    pub fn describe(mut self, phrase: impl Into<SharedString>) -> Self {
        self.phrase = Some(phrase.into());
        self
    }
}

impl RenderOnce for PlaceholderCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let patience = Delay::of(self.id.clone(), window, cx);
        let theme = cx.theme();
        let colors = [theme.background.control, theme.background.control_hover];
        let breathing = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let elapsed = waiting(window, cx);
                paint_breathing(area, radius::CONTROL, colors, elapsed, window);
            },
        );
        let appears = patience >= Patience::Show;
        let spoken = self.phrase.clone();
        let phrase = self.phrase.filter(|_| patience == Patience::Explain);
        div()
            .id(part(&self.id, "card"))
            .when_some(spoken, |card, phrase| {
                card.role(Role::Status).aria_label(phrase)
            })
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h(scaled(self.height))
            .p(scaled(space::S8))
            .children(appears.then(|| breathing.absolute().inset(px(0.0))))
            .children(phrase.map(|phrase| {
                div().relative().min_w_0().child(
                    Label::new(phrase, text::LABEL_SMALL)
                        .silent()
                        .color(theme.text.medium),
                )
            }))
    }
}

const RATIOS: [f32; 7] = [1.0, 1.35, 0.7, 1.2, 0.9, 0.65, 1.1];
const GRID_CARDS: usize = 60;

#[derive(IntoElement)]
pub(crate) struct PlaceholderGrid {
    id: ElementId,
    column: f32,
    phrase: SharedString,
    ratios: &'static [f32],
}

impl PlaceholderGrid {
    pub fn new(id: impl Into<ElementId>, column: f32, phrase: SharedString) -> Self {
        Self {
            id: id.into(),
            column,
            phrase,
            ratios: &RATIOS,
        }
    }

    pub fn in_squares(mut self) -> Self {
        self.ratios = &SQUARES;
        self
    }
}

impl RenderOnce for PlaceholderGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let patience = Delay::of(self.id, window, cx);
        let (theme, column, ratios) = (cx.theme(), self.column, self.ratios);
        let colors = [theme.background.control, theme.background.control_hover];
        let cards = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let scale = UiScale::of(window);
                let width = scale.points(area.size.width) - 2.0 * space::S12;
                let heights = (0..GRID_CARDS).map(|index| ratios[index % ratios.len()]);
                let layout = TileLayout::compute(heights, width, column, space::S12);
                let elapsed = waiting(window, cx);
                let end = f64::from(scale.points(area.size.height));
                for place in layout.in_range(0.0..end) {
                    let corner = point(
                        scale.draw(place.x + space::S12),
                        scale.draw(place.top as f32 + space::S12),
                    );
                    let card = Bounds::new(
                        area.origin + corner,
                        size(scale.draw(place.width), scale.draw(place.height)),
                    );
                    paint_breathing(card, radius::CONTROL, colors, elapsed, window);
                }
            },
        );
        let explains = patience == Patience::Explain;
        div()
            .id("waiting-grid")
            .role(Role::Status)
            .aria_label(self.phrase.clone())
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .children((patience >= Patience::Show).then(|| cards.absolute().inset(px(0.0))))
            .children(explains.then(|| {
                div()
                    .relative()
                    .p(scaled(space::S8))
                    .rounded(scaled(radius::CONTROL))
                    .bg(to_hsla(theme.background.panel))
                    .child(
                        Label::new(self.phrase, text::BODY_MEDIUM)
                            .silent()
                            .color(theme.text.medium),
                    )
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_starts_and_ends_outside_the_cards() {
        let at = |beat: u32| middle_of_band(duration::BEAT * beat, 100.0);
        assert_eq!(at(0), -8.0);
        assert!(at(83) > 107.0);
        assert_eq!(at(84), at(0));
    }

    #[test]
    fn the_band_enters_slowly_and_crosses_fast() {
        let at = |beat: u32| middle_of_band(duration::BEAT * beat, 100.0);
        assert!(at(10) - at(0) < 5.0);
        assert!(at(45) - at(35) > 20.0);
    }
}
