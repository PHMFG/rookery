use gpui::{App, FocusHandle, GlobalElementId, Window};

use super::Overlay;
use crate::control_place::{focus_at, place_of};

pub(super) struct FocusTrail {
    region: FocusHandle,
    shown: Overlay,
    outside: Option<FocusHandle>,
    origin: Option<Origin>,
}

struct Origin {
    focus: FocusHandle,
    place: Option<GlobalElementId>,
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
    fn of_the_focus(outside: Option<FocusHandle>, window: &Window, cx: &App) -> Option<Self> {
        let focus = window
            .focused(cx)
            .filter(|focus| focus.is_rendered(window))
            .or(outside)?;
        let place = place_of(&focus, cx);
        Some(Self { focus, place })
    }

    fn go_back(self, window: &mut Window, cx: &mut App) {
        let same_place = || focus_at(self.place.as_ref()?, cx);
        let origin = Some(self.focus.clone())
            .filter(|focus| focus.is_rendered(window))
            .or_else(same_place)
            .filter(|focus| focus.is_rendered(window));
        if let Some(focus) = origin {
            focus.focus(window, cx);
        }
    }
}
