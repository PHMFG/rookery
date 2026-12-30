use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, size,
};
use rookery_tokens::{Color, cell, curve, duration, height, space, text};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::label::Label;
use crate::motion::clock::{now, on_beat, still};
use crate::motion::curve::between;
use crate::motion::painting::paint_plain;
use crate::motion::playback::Timeline;
use crate::scale::{UiScale, scaled};

const RISE: Duration = Duration::from_millis(100);
const DESCENT: Duration = duration::SLIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    from: f32,
    to: f32,
    timeline: Timeline,
}

impl Note {
    fn volume(&self, now: Instant) -> f32 {
        let curve = if self.to > self.from {
            curve::EASE_OUT
        } else {
            curve::S
        };
        between(self.from, self.to, self.timeline.progress(curve, now))
    }

    fn go(self, to: f32, now: Instant) -> Self {
        if to == self.to {
            return self;
        }
        let from = self.volume(now);
        let duration = if to > from { RISE } else { DESCENT };
        Self {
            from,
            to,
            timeline: Timeline::new(duration, now),
        }
    }
}

#[derive(Default)]
struct Chorus {
    notes: Vec<Note>,
}

impl Chorus {
    fn sing(&mut self, volumes: &[f32], now: Instant) -> Vec<f32> {
        let stops = volumes.iter().skip(self.notes.len()).map(|volume| Note {
            from: *volume,
            to: *volume,
            timeline: Timeline::at_end(RISE, now),
        });
        self.notes.extend(stops.collect::<Vec<_>>());
        self.notes.truncate(volumes.len());
        for (note, volume) in self.notes.iter_mut().zip(volumes) {
            *note = note.go(*volume, now);
        }
        self.notes.iter().map(|note| note.volume(now)).collect()
    }

    fn next_tick(&self, now: Instant) -> Option<Instant> {
        self.notes
            .iter()
            .filter_map(|note| note.timeline.next_tick(now))
            .min()
    }
}

fn to_cells(volume: f32, height: f32) -> f32 {
    let fitting = (height / cell::MOTION).floor();
    (volume.clamp(0.0, 1.0) * fitting).round().max(1.0)
}

fn paint(area: Bounds<Pixels>, volumes: &[f32], color: Color, window: &mut Window) {
    let (step, scale) = (cell::MOTION + space::S2, UiScale::of(window));
    for (index, volume) in volumes.iter().enumerate() {
        let bar_height = scale.cell() * to_cells(*volume, scale.points(area.size.height));
        let origin = point(
            area.left() + scale.draw(step * index as f32),
            area.bottom() - bar_height,
        );
        let bar = Bounds::new(origin, size(scale.cell(), bar_height));
        paint_plain(bar, 0.0, color, window);
    }
}

#[derive(IntoElement)]
pub struct SoundBars {
    id: ElementId,
    name: SharedString,
    volumes: Vec<f32>,
    playback: Playback,
    time: Option<SharedString>,
}

impl SoundBars {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        playback: Playback,
        volumes: impl IntoIterator<Item = f32>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            volumes: volumes.into_iter().collect(),
            playback,
            time: None,
        }
    }

    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        self.time = Some(time.into());
        self
    }
}

impl RenderOnce for SoundBars {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let chorus = window.use_keyed_state(part(&self.id, "chorus"), cx, |_, _| Chorus::default());
        let fixed = self.playback == Playback::Paused || still(cx);
        let volumes = self.volumes;
        let width = volumes.len() as f32 * (cell::MOTION + space::S2);
        let bars = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                if fixed {
                    return paint(area, &volumes, theme.accent_text, window);
                }
                let now = now(cx);
                let (current, next_tick) = chorus.update(cx, |chorus, _| {
                    (chorus.sing(&volumes, now), chorus.next_tick(now))
                });
                paint(area, &current, theme.accent_text, window);
                on_beat(next_tick, window, cx);
            },
        );
        let spoken = self.time.clone().unwrap_or_else(|| {
            match self.playback {
                Playback::Playing => "playing",
                Playback::Paused => "paused",
            }
            .into()
        });
        div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.name)
            .aria_value(spoken)
            .flex()
            .items_center()
            .gap(scaled(space::S8))
            .child(bars.w(scaled(width)).h(scaled(height::CONTROL)))
            .children(
                self.time
                    .map(|time| Label::new(time, text::LABEL_SMALL).color(theme.text.medium)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rises_fast_and_falls_slowly() {
        let start = Instant::now();
        let mut chorus = Chorus::default();
        chorus.sing(&[0.0], start);
        chorus.sing(&[1.0], start);
        let risen = start + RISE;
        assert_eq!(chorus.sing(&[1.0], risen), [1.0]);
        chorus.sing(&[0.0], risen);
        let descending = chorus.sing(&[0.0], risen + RISE)[0];
        assert!(descending > 0.5, "{descending}");
        assert_eq!(chorus.sing(&[0.0], risen + DESCENT), [0.0]);
    }

    #[test]
    fn its_height_is_whole_cells_and_it_never_vanishes() {
        assert_eq!(to_cells(0.0, 28.0), 1.0);
        assert_eq!(to_cells(0.5, 28.0), 4.0);
        assert_eq!(to_cells(9.0, 28.0), 7.0);
    }
}
