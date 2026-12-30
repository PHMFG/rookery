use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{App, IntoElement, ParentElement, SharedString, Styled, Window, canvas, div, px};
use rookery_tokens::{curve, duration, space, text};

use crate::appearance::ThemeExt;
use crate::icon::Icon;
use crate::label::Label;
use crate::motion::clock::{now, on_beat, on_next_frame, still};
use crate::motion::entrance::fade_in;
use crate::motion::outline::Departure;
use crate::motion::painting::{Stroke, run_stroke};
use crate::motion::playback::{Slide, Timeline};
use crate::scale::scaled;
use crate::size;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Warning {
    phrase: Option<SharedString>,
    since: Option<Instant>,
}

impl Warning {
    pub fn set(&mut self, phrase: Option<SharedString>, cx: &mut App) {
        let appeared = phrase.is_some() && self.phrase.is_none();
        if appeared {
            self.since = (!still(cx)).then(|| now(cx));
        } else if phrase.is_none() {
            self.since = None;
        }
        self.phrase = phrase;
    }

    pub fn phrase(&self) -> Option<SharedString> {
        self.phrase.clone()
    }

    pub fn outline(&self, radius: f32) -> Option<impl IntoElement + use<>> {
        self.phrase.as_ref()?;
        let timeline = self
            .since
            .map(|since| Timeline::new(duration::NOTICE, since));
        let outline = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let now = now(cx);
                let stroke = Stroke {
                    radius,
                    thickness: size::RING,
                    color: cx.theme().signal.error,
                };
                let progress =
                    timeline.map_or(1.0, |timeline| timeline.progress(curve::EASE_OUT, now));
                run_stroke(area, &stroke, Departure::LeftSide, progress, window);
                on_beat(
                    timeline.and_then(|timeline| timeline.next_tick(now)),
                    window,
                    cx,
                );
            },
        );
        Some(outline.absolute().inset(px(0.0)))
    }

    pub fn caption(&self, window: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
        let phrase = self.phrase.clone()?;
        let color = cx.theme().signal.error;
        let now = now(cx);
        let entry = self.since.map(|since| Slide::new(duration::TEXT, since));
        let progress = entry.map_or(1.0, |entry| entry.progress(curve::EASE_OUT, now));
        if progress < 1.0 {
            on_next_frame(window);
        }
        let row = div()
            .flex()
            .gap(scaled(space::S4))
            .child(Icon::Alert.at_size(size::SMALL_ICON, color))
            .child(
                div().when(size::is_cramped(window), Styled::min_w_0).child(
                    Label::new(phrase, text::LABEL_SMALL)
                        .id("error")
                        .color(color),
                ),
            );
        Some(fade_in(row, progress))
    }
}
