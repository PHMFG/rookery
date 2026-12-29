use std::collections::HashMap;

use gpui::{
    App, Context, ElementId, FocusHandle, Global, GlobalElementId, WeakFocusHandle, Window,
};

use crate::control::part;

#[derive(Default)]
struct Places(HashMap<GlobalElementId, WeakFocusHandle>);

impl Global for Places {}

pub(crate) fn control_focus(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(part(id, "focus"), cx, |window, cx| {
            let focus = cx.focus_handle().tab_stop(true);
            remember(&focus, window, cx);
            focus
        })
        .read(cx)
        .clone()
}

pub(crate) fn place_of(focus: &FocusHandle, cx: &App) -> Option<GlobalElementId> {
    let Places(places) = cx.try_global()?;
    places
        .iter()
        .find_map(|(place, other)| (other == focus).then(|| place.clone()))
}

pub(crate) fn focus_at(place: &GlobalElementId, cx: &App) -> Option<FocusHandle> {
    let Places(places) = cx.try_global()?;
    places.get(place)?.upgrade()
}

fn remember(focus: &FocusHandle, window: &mut Window, cx: &mut Context<FocusHandle>) {
    let place = window.with_global_id("place".into(), |place, _| place.clone());
    let Places(places) = cx.default_global();
    places.insert(place.clone(), focus.downgrade());
    cx.on_release(move |focus, cx| {
        let Places(places) = cx.default_global();
        if places.get(&place).is_some_and(|current| current == focus) {
            places.remove(&place);
        }
    })
    .detach();
}
