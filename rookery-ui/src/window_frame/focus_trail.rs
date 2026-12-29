use gpui::{App, FocusHandle, Window};

use super::Overlay;

pub(super) struct FocusTrail {
    region: FocusHandle,
    shown: Overlay,
    outside: Option<FocusHandle>,
    origin: Option<Origin>,
}

struct Origin {
    focus: FocusHandle,
    tab_stop: Option<usize>,
}

impl FocusTrail {
    pub fn follow(shown: Overlay, window: &mut Window, cx: &mut App) -> FocusHandle {
        let trail = window.use_keyed_state("focus-trail", cx, |_, cx| Self {
            region: cx.focus_handle(),
            shown,
            outside: None,
            origin: None,
        });
        let (region, before) = trail.read_with(cx, |trail, _| (trail.region.clone(), trail.shown));
        if before == shown {
            if shown == Overlay::Nothing {
                let outside = window.focused(cx);
                trail.update(cx, |trail, _| trail.outside = outside);
            }
            return region;
        }
        if before == Overlay::Nothing {
            let outside = trail.update(cx, |trail, _| trail.outside.take());
            let origin = Origin::of_the_focus(outside, window, cx);
            trail.update(cx, |trail, _| trail.origin = origin);
        }
        trail.update(cx, |trail, _| trail.shown = shown);
        if shown != Overlay::Nothing {
            let region = region.clone();
            window.defer(cx, move |window, cx| enter(&region, window, cx));
        } else if region.contains_focused(window, cx) {
            let origin = trail.update(cx, |trail, _| trail.origin.take());
            let inside = window.focused(cx);
            window.defer(cx, move |window, cx| {
                let stayed = window.focused(cx).is_some_and(|focus| {
                    Some(&focus) == inside.as_ref() && focus.is_rendered(window)
                });
                if let Some(origin) = origin.filter(|_| !stayed) {
                    origin.go_back(window, cx);
                }
            });
        }
        region
    }
}

fn enter(region: &FocusHandle, window: &mut Window, cx: &mut App) {
    if region.contains_focused(window, cx) {
        return;
    }
    region.focus(window, cx);
    window.focus_next(cx);
    if !region.contains_focused(window, cx) {
        region.focus(window, cx);
    }
}

impl Origin {
    fn of_the_focus(
        outside: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Self> {
        let current = window.focused(cx)?;
        let focus = if current.is_rendered(window) {
            current.clone()
        } else {
            outside?
        };
        let tab_stop = tab_stop_of(&focus, window, cx);
        current.focus(window, cx);
        Some(Self { focus, tab_stop })
    }

    fn go_back(self, window: &mut Window, cx: &mut App) {
        if self.focus.is_rendered(window) {
            self.focus.focus(window, cx);
        } else if let Some(tab_stop) = self.tab_stop {
            window.blur(cx);
            (0..=tab_stop).for_each(|_| window.focus_next(cx));
        }
    }
}

fn tab_stop_of(focus: &FocusHandle, window: &mut Window, cx: &mut App) -> Option<usize> {
    window.blur(cx);
    window.focus_next(cx);
    let first = window.focused(cx)?;
    let mut current = first.clone();
    let mut tab_stop = 0;
    while current != *focus {
        window.focus_next(cx);
        current = window.focused(cx)?;
        tab_stop += 1;
        if current == first {
            return None;
        }
    }
    Some(tab_stop)
}
