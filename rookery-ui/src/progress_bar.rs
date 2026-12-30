use std::time::Instant;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, div,
};
use rookery_tokens::{cell, curve};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, still};
use crate::motion::curve::between;
use crate::motion::front::bayer;
use crate::motion::painting::{grid_of, paint_cells, paint_plain};
use crate::motion::playback::Timeline;
use crate::scale::{UiScale, scaled};

const COLUMNS: usize = 36;
const ROWS: usize = 2;
const FRAYED_COLUMNS: usize = 4;
const ADVANCE_BEATS: u32 = 18;

#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    name: SharedString,
    fraction: f32,
}

impl ProgressBar {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, fraction: f32) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            fraction: in_columns(fraction),
        }
    }
}

struct Flight {
    from: f32,
    to: f32,
    timeline: Option<Timeline>,
}

impl Flight {
    fn at_rest(columns: f32) -> Self {
        Self {
            from: columns,
            to: columns,
            timeline: None,
        }
    }

    fn go(&mut self, to: f32, now: Instant, still: bool) {
        if still {
            *self = Self::at_rest(to);
        } else if to != self.to {
            *self = Self {
                from: self.columns(now),
                to,
                timeline: Some(Timeline::from_beats(ADVANCE_BEATS, now)),
            };
        }
        self.timeline = self.timeline.filter(|timeline| !timeline.finished(now));
    }

    fn columns(&self, now: Instant) -> f32 {
        self.timeline.map_or(self.to, |timeline| {
            between(self.from, self.to, timeline.progress(curve::EASE_OUT, now))
        })
    }

    fn tip(&self, now: Instant, still: bool) -> Cap {
        let filled = self.columns(now).floor() as usize;
        if still || (filled == COLUMNS && self.timeline.is_none()) {
            Cap::Closed(filled)
        } else {
            Cap::Frayed(filled)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cap {
    Closed(usize),
    Frayed(usize),
}

fn in_columns(fraction: f32) -> f32 {
    let fraction = if fraction.is_nan() { 0.0 } else { fraction };
    (fraction.clamp(0.0, 1.0) * COLUMNS as f32).floor()
}

impl Cap {
    fn lit_in(self, columns: usize, cell: GridCell) -> bool {
        self.lit(GridCell {
            column: cell.column * COLUMNS / columns.clamp(1, COLUMNS),
            ..cell
        })
    }

    fn lit(self, cell: GridCell) -> bool {
        match self {
            Self::Closed(filled) => cell.column < filled,
            Self::Frayed(filled) => {
                let missing = filled.saturating_sub(cell.column);
                let density = missing as f32 / (FRAYED_COLUMNS + 1) as f32;
                bayer(cell.column, cell.row) < density
            }
        }
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let to = self.fraction;
        let flight =
            window.use_keyed_state(part(&self.id, "flight"), cx, |_, _| Flight::at_rest(to));
        div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .aria_label(self.name)
            .aria_numeric_value(f64::from(to * 100.0 / COLUMNS as f32).floor())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(100.0)
            .flex_none()
            .w(scaled(cell::MOTION * COLUMNS as f32))
            .max_w_full()
            .h(scaled(cell::MOTION * ROWS as f32))
            .child(
                canvas(
                    |_, _, _| (),
                    move |area, (), window, cx| {
                        let (now, still) = (now(cx), still(cx));
                        let (tip, next_tick) = flight.update(cx, |flight, _| {
                            flight.go(to, now, still);
                            let next_tick =
                                flight.timeline.and_then(|timeline| timeline.next_tick(now));
                            (flight.tip(now, still), next_tick)
                        });
                        paint_plain(area, 0.0, theme.background.control_hover, window);
                        let (columns, _) = grid_of(area, UiScale::of(window));
                        let lit = |cell| tip.lit_in(columns, cell);
                        paint_cells(area, 0.0, theme.accent_text, lit, window);
                        on_beat(next_tick, window, cx);
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use rookery_tokens::duration;

    use super::*;

    fn lit_in_row(tip: Cap) -> usize {
        (0..COLUMNS)
            .filter(|column| {
                tip.lit(GridCell {
                    column: *column,
                    row: 0,
                })
            })
            .count()
    }

    #[test]
    fn width_grows_one_cell_at_a_time() {
        assert_eq!(in_columns(0.5), 18.0);
        assert_eq!(in_columns(0.51), 18.0);
        assert_eq!(in_columns(7.0), COLUMNS as f32);
        assert_eq!(in_columns(f32::NAN), 0.0);
    }

    #[test]
    fn tip_stays_dithered_until_it_closes_at_one_hundred() {
        let now = Instant::now();
        let tip = |columns| Flight::at_rest(columns).tip(now, false);
        assert!(lit_in_row(tip(20.0)) < 20);
        assert!(tip(20.0).lit(GridCell { column: 15, row: 1 }));
        assert_eq!(lit_in_row(tip(COLUMNS as f32)), COLUMNS);
        assert_eq!(lit_in_row(tip(0.0)), 0);
    }

    #[test]
    fn a_bar_without_room_shows_the_same_part_in_fewer_cells() {
        let lit = |filled, columns| {
            (0..columns)
                .filter(|column| {
                    Cap::Closed(filled).lit_in(
                        columns,
                        GridCell {
                            column: *column,
                            row: 0,
                        },
                    )
                })
                .count()
        };
        assert_eq!(lit(18, COLUMNS), 18);
        assert_eq!(lit(18, 24), 12);
        assert_eq!(lit(COLUMNS, 24), 24);
        assert_eq!(lit(0, 24), 0);
    }

    #[test]
    fn the_tip_runs_to_the_new_value_in_eighteen_beats() {
        let start = Instant::now();
        let mut flight = Flight::at_rest(4.0);
        flight.go(24.0, start, false);
        let at = |beat| flight.columns(start + duration::BEAT * beat);
        assert!(at(0) > 4.0 && at(5) > 16.0 && at(16) < 24.0);
        assert_eq!(at(17), 24.0);
    }

    #[test]
    fn with_reduced_motion_the_tip_does_not_fray() {
        let now = Instant::now();
        let mut flight = Flight::at_rest(4.0);
        flight.go(20.0, now, true);
        assert_eq!(flight.tip(now, true), Cap::Closed(20));
    }
}
