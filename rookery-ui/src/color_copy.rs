use std::time::Instant;

use gpui::{
    App, Bounds, ClipboardItem, ElementId, Entity, IntoElement, Pixels, SharedString, Styled, Task,
    Window, canvas,
};
use rookery_tokens::{Color, cell, curve, duration};

use crate::layer::{Layer, Placement, suspend};
use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, on_next_frame, still};
use crate::motion::curve::{progress, span};
use crate::motion::entrance::fade_in;
use crate::motion::front::bayer;
use crate::motion::painting::{grid_of, paint_cells};
use crate::motion::playback::{Slide, Timeline};
use crate::scale::UiScale;
use crate::size;
use crate::tooltip::bubble;
use crate::unfold::Unfold;

const REACH: usize = 6;
const BETWEEN_OUTLINES: f32 = 0.2;
const STARTS_FADING: f32 = 0.35;
const SLACK: f32 = REACH as f32 * cell::MOTION;

#[derive(Default)]
pub(crate) struct CopyFeedback {
    done: Option<Instant>,
    with_echo: bool,
    _some: Option<Task<()>>,
}

impl CopyFeedback {
    pub fn done(&self) -> bool {
        self.done.is_some()
    }

    pub fn of(id: ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(id, cx, |_, _| Self::default())
    }
}

pub(crate) fn copy_value(copy: &Entity<CopyFeedback>, value: &SharedString, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
    let (now, with_echo) = (now(cx), !still(cx));
    copy.update(cx, |copy, cx| {
        let expiry = cx.spawn(async move |copy, cx| {
            cx.background_executor().timer(size::COPIED_DURATION).await;
            let _control_gone = copy.update(cx, |copy, cx| {
                *copy = CopyFeedback::default();
                cx.notify();
            });
        });
        *copy = CopyFeedback {
            done: Some(now),
            with_echo,
            _some: Some(expiry),
        };
        cx.notify();
    });
}

fn on_outline(cell: GridCell, grid: (usize, usize), time: f32) -> bool {
    let border = |position: usize, total: usize| position.min(total.saturating_sub(1 + position));
    let from_edge = border(cell.column, grid.0).min(border(cell.row, grid.1));
    if from_edge >= REACH {
        return false;
    }
    let distance = REACH - from_edge;
    [0.0, BETWEEN_OUTLINES].into_iter().any(|delay| {
        let part = span(time, delay, 1.0 - BETWEEN_OUTLINES + delay);
        let ring = (progress(curve::EASE_OUT, part) * REACH as f32).ceil() as usize;
        let lost = span(part, STARTS_FADING, 1.0);
        part > 0.0 && distance == ring && bayer(cell.column, cell.row) >= lost
    })
}

fn paint(area: Bounds<Pixels>, timeline: Timeline, color: Color, window: &mut Window, cx: &App) {
    let now = now(cx);
    if timeline.finished(now) {
        return;
    }
    let (grid, time) = (grid_of(area, UiScale::of(window)), timeline.fraction(now));
    paint_cells(
        area,
        0.0,
        color,
        |cell| on_outline(cell, grid, time),
        window,
    );
    on_beat(timeline.next_tick(now), window, cx);
}

pub(crate) fn feedback(
    copy: &Entity<CopyFeedback>,
    color: Color,
    window: &Window,
    cx: &App,
) -> Vec<impl IntoElement + use<>> {
    let copy = copy.read(cx);
    let Some(done) = copy.done else {
        return Vec::new();
    };
    let arrival = if copy.with_echo {
        Slide::new(duration::TEXT, done).progress(curve::EASE_OUT, now(cx))
    } else {
        1.0
    };
    if arrival < 1.0 {
        on_next_frame(window);
    }
    let tooltip = suspend(
        fade_in(
            bubble("Copied".into(), None, Unfold::ready(), window, cx),
            arrival,
        ),
        Placement::Below,
        Layer::Notice,
    );
    let echo = copy.with_echo.then(|| {
        let timeline = Timeline::new(duration::CONTENT, done);
        let outlines = canvas(
            |_, _, _| (),
            move |area, (), window, cx| paint(area, timeline, color, window, cx),
        );
        suspend(
            outlines.size_full(),
            Placement::Around(SLACK),
            Layer::Notice,
        )
    });
    echo.into_iter().chain([tooltip]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: (usize, usize) = (17, 17);

    fn lit_cells(time: f32) -> Vec<GridCell> {
        (0..GRID.1)
            .flat_map(|row| (0..GRID.0).map(move |column| GridCell { column, row }))
            .filter(|cell| on_outline(*cell, GRID, time))
            .collect()
    }

    #[test]
    fn outlines_leave_the_swatch_and_vanish_before_the_end() {
        assert!(lit_cells(0.0).is_empty());
        assert!(!lit_cells(0.1).is_empty());
        assert!(lit_cells(1.0).is_empty());
        for part in 0..=20 {
            assert!(
                lit_cells(part as f32 / 20.0).iter().all(|cell| {
                    !(6..11).contains(&cell.column) || !(6..11).contains(&cell.row)
                })
            );
        }
    }

    #[test]
    fn midway_there_are_two_outlines() {
        let middle = lit_cells(0.35);
        let distances: std::collections::BTreeSet<usize> = middle
            .iter()
            .map(|cell| {
                let border = |position: usize| position.min(16 - position);
                border(cell.column).min(border(cell.row))
            })
            .collect();
        assert_eq!(distances.len(), 2);
    }
}
