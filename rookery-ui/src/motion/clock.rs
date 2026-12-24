use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, ElementId, EntityId, Global, Window, WindowId};

use crate::motion::playback::Cycle;
use crate::motion::system;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    System,
    Full,
    Reduced,
}

#[derive(Default)]
struct Clock {
    motion: Motion,
    marked: RefCell<HashMap<(WindowId, EntityId), Instant>>,
    waits: RefCell<HashMap<WindowId, Cycle>>,
}

impl Global for Clock {}

pub(crate) fn register(cx: &mut App) {
    cx.set_global(Clock::default());
    check(cx);
}

pub fn set_motion(cx: &mut App, motion: Motion) {
    cx.global_mut::<Clock>().motion = motion;
    check(cx);
}

fn check(cx: &mut App) {
    let scale_down = match cx.global::<Clock>().motion {
        Motion::System => system::reduces_motion(),
        Motion::Full => false,
        Motion::Reduced => true,
    };
    cx.set_reduce_motion(scale_down);
}

pub(crate) fn still(cx: &mut App) -> bool {
    check(cx);
    cx.reduce_motion()
}

pub(crate) fn now(cx: &App) -> Instant {
    cx.background_executor().now()
}

pub(crate) fn birth(id: ElementId, window: &mut Window, cx: &mut App) -> Option<Instant> {
    *window
        .use_keyed_state(id, cx, |_, cx| (!still(cx)).then(|| now(cx)))
        .read(cx)
}

pub(crate) fn on_next_frame(window: &Window) {
    window.request_animation_frame();
}

pub(crate) fn on_beat(when: Option<Instant>, window: &mut Window, cx: &App) {
    let Some(when) = when else {
        return;
    };
    let key = (window.window_handle().window_id(), window.current_view());
    let mut marked = cx.global::<Clock>().marked.borrow_mut();
    match marked.get_mut(&key) {
        Some(checked) => *checked = when.min(*checked),
        None => {
            marked.insert(key, when);
            wait(key, window);
        }
    }
}

pub(crate) fn waiting(window: &mut Window, cx: &mut App) -> Option<Duration> {
    if still(cx) {
        return None;
    }
    let now = now(cx);
    let (elapsed, next_tick) = {
        let mut waits = cx.global::<Clock>().waits.borrow_mut();
        let wait = waits.entry(window.window_handle().window_id()).or_default();
        if window.is_window_active() {
            wait.resume(now);
        } else {
            wait.stop(now);
        }
        (wait.elapsed(now), wait.next_tick(now))
    };
    on_beat(next_tick, window, cx);
    Some(elapsed)
}

fn wait(key: (WindowId, EntityId), window: &Window) {
    window.on_next_frame(move |window, cx| {
        let now = now(cx);
        let mut marked = cx.global::<Clock>().marked.borrow_mut();
        let arrived = marked.get(&key).is_none_or(|when| *when <= now);
        if arrived {
            marked.remove(&key);
            drop(marked);
            cx.notify(key.1);
        } else {
            drop(marked);
            wait(key, window);
        }
    });
}
