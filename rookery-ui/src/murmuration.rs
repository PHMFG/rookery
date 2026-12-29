use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point,
    px,
};
use rookery_tokens::{Color, curve, duration, front, radius, space, text};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::label::Label;
use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, still, waiting};
use crate::motion::curve::span;
use crate::motion::flock::{BIRDS, bird, jitter};
use crate::motion::front::Advance;
use crate::motion::painting::{grid_of, paint_cell, paint_cells, paint_plain};
use crate::motion::playback::{Timeline, beats, lap};
use crate::photo_reveal::LoadState;
use crate::placeholder_card::{Delay, Patience};
use crate::scale::{UiScale, scaled};

const START_VANISHING: f32 = 0.3;

struct FlyAgain {
    load: LoadState,
    timeline: Option<Timeline>,
    last_lap: f32,
}

impl FlyAgain {
    fn change(&mut self, load: LoadState, now: Instant, still: bool) {
        if load != self.load {
            let opened = load == LoadState::Ready && !still;
            self.timeline = opened.then(|| Timeline::new(duration::CONTENT, now));
            self.load = load;
        }
        self.timeline = self.timeline.filter(|timeline| !timeline.finished(now));
    }
}

fn lap_position(elapsed: Duration) -> f32 {
    lap(elapsed, duration::WAIT) as f32 / beats(duration::WAIT) as f32
}

fn paint_flock(area: Bounds<Pixels>, lap: f32, opening: f32, color: Color, window: &mut Window) {
    let scale = UiScale::of(window);
    let to_cells = |size: Pixels, part: f32| {
        let half = scale.cells(size) / 2.0;
        scale.cell() * (half + half * part).floor()
    };
    let gone = span(opening, START_VANISHING, 1.0);
    for number in (0..BIRDS).filter(|number| jitter(*number) >= gone) {
        let (x, y) = bird(number, lap, opening);
        let place =
            area.origin + point(to_cells(area.size.width, x), to_cells(area.size.height, y));
        if area.contains(&place) {
            paint_cell(place, color, window);
        }
    }
}

#[derive(IntoElement)]
pub struct Murmuration {
    id: ElementId,
    load: LoadState,
    step: SharedString,
    image: AnyElement,
}

impl Murmuration {
    pub fn new(
        id: impl Into<ElementId>,
        load: LoadState,
        step: impl Into<SharedString>,
        image: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            load,
            step: step.into(),
            image: image.into_any_element(),
        }
    }
}

impl RenderOnce for Murmuration {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let load = self.load;
        let patience = Delay::of(part(&self.id, "delay"), window, cx);
        let fly_again = window.use_keyed_state(self.id, cx, |_, _| FlyAgain {
            load,
            timeline: None,
            last_lap: 0.0,
        });
        let theme = cx.theme();
        let (background, birds) = (theme.background.control, theme.accent_text);
        let flock = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let (now, still) = (now(cx), still(cx));
                let (timeline, last) = fly_again.update(cx, |fly_again, _| {
                    fly_again.change(load, now, still);
                    (fly_again.timeline, fly_again.last_lap)
                });
                if let Some(timeline) = timeline {
                    let grid = grid_of(area, UiScale::of(window));
                    let middle = (grid.0 as f32 / 2.0, grid.1 as f32 / 2.0);
                    let progress = timeline.progress(curve::EASE_OUT, now);
                    let opened = Advance::from_point(middle, front::MEDIUM, progress).on_grid(grid);
                    let covered = |cell: GridCell| !opened(cell);
                    paint_cells(area, radius::CONTROL, background, covered, window);
                    paint_flock(area, last, progress, birds, window);
                    on_beat(timeline.next_tick(now), window, cx);
                } else if load == LoadState::Loading {
                    paint_plain(area, radius::CONTROL, background, window);
                    if let Some(elapsed) = waiting(window, cx) {
                        let lap = lap_position(elapsed);
                        fly_again.update(cx, |fly_again, _| fly_again.last_lap = lap);
                        paint_flock(area, lap, 0.0, birds, window);
                    }
                }
            },
        );
        let explains = load == LoadState::Loading && patience == Patience::Explain;
        let drawing = div().id("murmuration").relative().size_full();
        let drawing = match load {
            LoadState::Loading => drawing.role(Role::Status).aria_label(self.step.clone()),
            LoadState::Ready => drawing,
        };
        drawing
            .child(self.image)
            .child(flock.absolute().inset(px(0.0)))
            .children(explains.then(|| {
                div()
                    .absolute()
                    .left(scaled(space::S12))
                    .bottom(scaled(space::S12))
                    .child(
                        Label::new(self.step, text::LABEL_SMALL)
                            .silent()
                            .color(theme.text.medium),
                    )
            }))
    }
}
