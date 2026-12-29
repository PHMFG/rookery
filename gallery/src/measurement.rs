use std::time::Duration;

use gpui::{App, Context, Global, WeakEntity, Window};
use rookery_measure::Probe;
use rookery_tokens::ColorMode;
use rookery_ui::{Motion, ThemeExt, set_color_mode, set_motion};

use crate::window::Gallery;

const REST: Duration = Duration::from_secs(3);
const SCROLL_DURATION: Duration = Duration::from_secs(4);
const SCROLL_RUNS: [(&str, f64); 3] = [
    ("slow", 1_500.0),
    ("fast", 12_000.0),
    ("dragging the scroll bar", 400_000.0),
];

struct Rehearsal {
    name: &'static str,
    times: u32,
    each: Duration,
    act: fn(&mut Gallery, &mut Window, &mut Context<Gallery>),
}

const REHEARSALS: [Rehearsal; 3] = [
    Rehearsal {
        name: "motion: Nightfall across the whole window",
        times: 4,
        each: Duration::from_millis(1_300),
        act: |_, _, cx| {
            let other = match cx.theme().mode {
                ColorMode::Light => ColorMode::Dark,
                ColorMode::Dark => ColorMode::Light,
            };
            set_color_mode(cx, other);
        },
    },
    Rehearsal {
        name: "motion: Arrival of the photos",
        times: 3,
        each: Duration::from_millis(1_800),
        act: Gallery::search,
    },
    Rehearsal {
        name: "motion: Formation, from mosaic to list and back",
        times: 4,
        each: Duration::from_millis(1_000),
        act: Gallery::toggle_view,
    },
];

pub(crate) struct Measured(pub WeakEntity<Gallery>);

impl Global for Measured {}

pub(crate) async fn steps(probe: &mut Probe) {
    probe.opening().await;
    probe.rest(REST).await;
    probe.memory("idle").await;
    for (name, points_per_second) in SCROLL_RUNS {
        probe.scroll(name, points_per_second, SCROLL_DURATION).await;
        probe.memory(name).await;
    }
    go_back_to_the_top(probe);
    probe.thumbnails().await;
    probe.rest(REST).await;
    probe.memory("back at the top").await;
    probe.update(|_, cx| set_motion(cx, Motion::Full));
    for Rehearsal {
        name,
        times,
        each,
        act,
    } in REHEARSALS
    {
        let act = move |window: &mut Window, cx: &mut App| on_the_gallery(act, window, cx);
        probe.act(name, times, each, act).await;
    }
    probe.memory("after the motions").await;
}

fn go_back_to_the_top(probe: &mut Probe) {
    if let Some(mosaic) = probe.mosaic() {
        probe.update(|_, cx| mosaic.update(cx, |mosaic, cx| mosaic.scroll_to(0.0, cx)));
    }
}

fn on_the_gallery(
    act: fn(&mut Gallery, &mut Window, &mut Context<Gallery>),
    window: &mut Window,
    cx: &mut App,
) {
    let Measured(gallery) = cx.global::<Measured>();
    let _window_closed = gallery
        .clone()
        .update(cx, |gallery, cx| act(gallery, window, cx));
}
