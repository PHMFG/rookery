use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::button::OnClick;
use crate::control::{Availability, ControlParts, State, part};
use crate::icon::Icon;
use crate::mosaic::DraggedItems;
use crate::motion::background::Tones;
use crate::motion::clock::now;
use crate::nest::{Edge, Nest, leave, listen_for_files, listen_for_items, nest_border};
use crate::scale::scaled;
use crate::size;
use crate::stage::{Landing, landing_of, light_up, mark_place};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarLevel {
    #[default]
    First,
    Second,
}

type OnReceive = Box<dyn Fn(&DraggedItems, &mut Window, &mut App)>;
pub(crate) type OnDrop = Box<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct NavItem {
    id: ElementId,
    name: SharedString,
    icon: Icon,
    count: Option<SharedString>,
    level: SidebarLevel,
    state: State,
    on_click: Option<OnClick>,
    on_drop: Option<OnDrop>,
    on_receive: Option<OnReceive>,
}

impl NavItem {
    pub fn new(id: impl Into<ElementId>, icon: Icon, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon,
            count: None,
            level: SidebarLevel::First,
            state: State::Normal,
            on_click: None,
            on_drop: None,
            on_receive: None,
        }
    }

    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    pub fn level(mut self, level: SidebarLevel) -> Self {
        self.level = level;
        self
    }

    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub fn on_click(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(action));
        self
    }

    pub fn on_drop(mut self, action: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.on_drop = Some(Box::new(action));
        self
    }

    pub fn on_receive(
        mut self,
        action: impl Fn(&DraggedItems, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_receive = Some(Box::new(action));
        self
    }
}

fn shown_count(
    id: &ElementId,
    new: Option<SharedString>,
    landing: Landing,
    window: &mut Window,
    cx: &mut App,
) -> Option<SharedString> {
    let kept = window.use_keyed_state(part(id, "count"), cx, |_, _| new.clone());
    if landing != Landing::StillInFlight && *kept.read(cx) != new {
        kept.update(cx, |kept, _| *kept = new);
    }
    kept.read(cx).clone()
}

impl RenderOnce for NavItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let active = self.state == State::Active;
        let (style, color, icon_color, count_color, icon) = if active {
            (
                text::LABEL_MEDIUM,
                theme.text.strong,
                theme.accent_text,
                theme.chrome.active_count,
                self.icon.filled(),
            )
        } else {
            (
                text::BODY_MEDIUM,
                theme.chrome.text,
                theme.chrome.text,
                theme.chrome.text_medium,
                self.icon,
            )
        };
        let indent = match self.level {
            SidebarLevel::First => space::S4,
            SidebarLevel::Second => size::SECOND_LEVEL_INDENT,
        };
        let tones = if active {
            Tones {
                rest: Some(theme.chrome.active),
                hover: None,
                peck: Some(theme.background.control_hover),
            }
        } else {
            Tones {
                rest: None,
                hover: Some(theme.chrome.hover),
                peck: Some(theme.chrome.background),
            }
        };
        let nest = Nest::of(part(&self.id, "nest"), window, cx);
        let landing = landing_of(&self.id, window, cx);
        let count = shown_count(&self.id, self.count, landing, window, cx);
        let (place, folder) = (mark_place(self.id.clone()), self.id.clone());
        let outline_color = if active {
            theme.accent_text
        } else {
            theme.chrome.text
        };
        let border = Edge {
            radius: radius::CONTROL,
            dashed: None,
            depth: 1,
            color: outline_color,
        };
        ControlParts::new(self.id, Role::Button, self.name.clone(), radius::CONTROL)
            .ring_inside(outline_color)
            .inset_ring(if active { size::RING_GAP } else { 0.0 })
            .tones(tones)
            .build(with_style(div(), style), &Availability::Enabled, window, cx)
            .aria_selected(active)
            .when_some(count.clone(), |element, count| element.aria_value(count))
            .flex()
            .flex_none()
            .items_center()
            .gap(scaled(space::S4))
            .w_full()
            .h(scaled(height::CONTROL))
            .pl(scaled(indent))
            .pr(scaled(space::S8))
            .rounded(scaled(radius::CONTROL))
            .text_color(to_hsla(color))
            .child(place)
            .child(nest_border(&nest, border, landing == Landing::Lit))
            .child(icon.draw(icon_color))
            .child(div().flex_1().min_w_0().truncate().child(self.name))
            .children(count.map(|count| {
                with_style(div(), text::LABEL_SMALL)
                    .flex_none()
                    .text_color(to_hsla(count_color))
                    .child(count)
            }))
            .when_some(self.on_click, |element, action| element.on_click(action))
            .when_some(self.on_receive, |element, action| {
                let on_release_nest = nest.clone();
                listen_for_items(element, &nest).on_drop(move |items: &DraggedItems, window, cx| {
                    leave(&on_release_nest, cx);
                    if items.selection().is_empty() {
                        return;
                    }
                    light_up(folder.clone(), now(cx), window, cx);
                    action(items, window, cx);
                })
            })
            .when_some(self.on_drop, |element, action| {
                listen_for_files(element, &nest, None).on_drop(
                    move |paths: &ExternalPaths, window, cx| {
                        leave(&nest, cx);
                        action(paths.paths(), window, cx);
                    },
                )
            })
    }
}
