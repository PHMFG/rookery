use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, MouseMoveEvent, ParentElement, Pixels, Role, StatefulInteractiveElement, Styled,
    Text, Window, canvas, div,
};

use super::Mosaic;
use super::arrangement::ViewMode;
use crate::icon_button::IconButton;
use crate::item_card::{action_bar, badge, top_corner};
use crate::motion::clock::now;
use crate::tile_layout::TileRect;

pub(super) type Actions = Rc<dyn Fn(usize, &mut App) -> Vec<IconButton>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ActionOwner {
    generation: usize,
    index: usize,
}

struct Highlight {
    owner: ActionOwner,
    photo: Bounds<Pixels>,
    name: String,
    badge: Option<String>,
    actions: Actions,
    focus: FocusHandle,
}

impl Mosaic {
    pub fn with_actions(
        mut self,
        actions: impl Fn(usize, &mut App) -> Vec<IconButton> + 'static,
    ) -> Self {
        self.actions = Some(Rc::new(actions));
        self
    }

    pub(super) fn mouse_over(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mouse = Some(event.position);
        self.follow_pointer(event, cx);
        if self.offers_actions() && self.item_at(event.position) != self.highlighted {
            cx.notify();
        }
    }

    pub(super) fn on_enter_or_leave(
        &mut self,
        inside: &bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *inside {
            return;
        }
        self.pointer_left(cx);
        if self.mouse.take().is_some() && self.highlighted.is_some() {
            cx.notify();
        }
    }

    fn offers_actions(&self) -> bool {
        self.actions.is_some() && self.view != ViewMode::List
    }

    fn start_action(
        &mut self,
        owner: ActionOwner,
        click: &ClickEvent,
        window: &Window,
        cx: &App,
    ) -> bool {
        let since_the_first = click.click_count() < 2 || self.first_click == Some(owner);
        let can = owner.generation == self.generation && since_the_first;
        self.acting = can && self.action_bar_focus.contains_focused(window, cx);
        can
    }

    pub(super) fn set_highlight(
        &mut self,
        visible: &[TileRect],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let has_focus = self.action_bar_focus.contains_focused(window, cx);
        let last = self.action_focus.as_ref();
        let focus_returned = has_focus || last.is_some_and(|focus| focus.is_focused(window));
        if has_focus {
            self.action_focus = window.focused(cx);
        }
        self.acting &= !focus_returned && !self.focus.is_focused(window);
        let before = self.highlighted;
        self.highlighted = self
            .item_showing_actions(has_focus || self.acting, window, cx)
            .filter(|index| visible.iter().any(|place| place.index == *index));
        let stayed = before.is_some() && self.highlighted == before;
        if focus_returned && !stayed {
            let focus = self.focus.clone();
            window.defer(cx, move |window, cx| focus.focus(window, cx));
        }
    }

    fn item_showing_actions(&self, in_use: bool, window: &Window, cx: &App) -> Option<usize> {
        let idle = self.transition.is_none() && self.leaving.is_none() && self.marquee.is_none();
        if !self.offers_actions() || !idle || cx.has_active_drag() {
            return None;
        }
        if window.last_input_was_keyboard() {
            return if in_use {
                self.highlighted
            } else {
                self.focused().filter(|_| self.focus.is_focused(window))
            };
        }
        if self.preload.is_scrolling(now(cx)) {
            return None;
        }
        self.item_at(self.mouse?)
    }

    fn highlight(&self) -> Option<Highlight> {
        let index = self.highlighted?;
        let seen_item = self
            .seen
            .iter()
            .find(|seen_item| seen_item.index == index)?;
        Some(Highlight {
            owner: ActionOwner {
                generation: self.generation,
                index,
            },
            photo: seen_item.photo,
            name: self.source.name(index),
            badge: self.source.badge(index),
            actions: Rc::clone(self.actions.as_ref()?),
            focus: self.action_bar_focus.clone(),
        })
    }
}

fn silent_badge(describe: String, cx: &App) -> Div {
    badge(Text::new_inaccessible(describe.into()), cx)
}

pub(super) fn badge_only(describe: String, arrival: f32, cx: &App) -> AnyElement {
    let badge = silent_badge(describe, cx).opacity(arrival);
    div()
        .relative()
        .size_full()
        .child(top_corner(Some(badge.into_any_element()), None))
        .into_any_element()
}

pub(super) fn actions_layer(mosaic: Entity<Mosaic>) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            let highlight = mosaic.read(cx).highlight()?;
            let photo = highlight.photo;
            let mut corner = corner_with_actions(&mosaic, highlight, cx);
            corner.prepaint_as_root(photo.origin, photo.size.map(Into::into), window, cx);
            Some(corner)
        },
        |_, corner, window, cx| {
            if let Some(mut corner) = corner {
                corner.paint(window, cx);
            }
        },
    )
    .absolute()
    .size_full()
}

fn corner_with_actions(mosaic: &Entity<Mosaic>, highlight: Highlight, cx: &mut App) -> AnyElement {
    let owner = highlight.owner;
    let pressed = mosaic.clone();
    let buttons: Vec<_> = (highlight.actions)(owner.index, cx)
        .into_iter()
        .map(|button| {
            let mosaic = mosaic.clone();
            button.only_if(move |click, window, cx| {
                mosaic.update(cx, |mosaic, cx| {
                    mosaic.start_action(owner, click, window, cx)
                })
            })
        })
        .collect();
    let badge = highlight
        .badge
        .map(|describe| silent_badge(describe, cx).into_any_element());
    let actions = (!buttons.is_empty()).then(|| {
        action_bar(cx)
            .id(("actions", owner.index))
            .role(Role::Group)
            .aria_label(format!("Actions for {}", highlight.name))
            .track_focus(&highlight.focus)
            .capture_any_mouse_down(move |event, window, cx| {
                window.prevent_default();
                if event.click_count < 2 {
                    pressed.update(cx, |mosaic, _| mosaic.first_click = Some(owner));
                }
            })
            .children(buttons)
            .into_any_element()
    });
    div()
        .id(("corner", owner.generation))
        .relative()
        .size_full()
        .child(top_corner(badge, actions))
        .into_any_element()
}
