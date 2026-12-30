use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::{Availability, ControlParts, part};
use crate::icon::Icon;
use crate::icon_button::IconButton;
use crate::popup_menu::{MenuAnchor, MenuCommand, MenuEntry, PopupMenu};
use crate::scale::scaled;

const VISIBLE_LEVELS: usize = 3;
const MENU_NAME: &str = "Middle levels";

type OnGo = Rc<dyn Fn(&mut Window, &mut App)>;

struct Level {
    name: SharedString,
    go: OnGo,
}

#[derive(IntoElement)]
pub struct Breadcrumbs {
    id: ElementId,
    ancestors: Vec<Level>,
    current: SharedString,
}

impl Breadcrumbs {
    pub fn new(id: impl Into<ElementId>, current: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            ancestors: Vec::new(),
            current: current.into(),
        }
    }

    pub fn ancestor(
        mut self,
        name: impl Into<SharedString>,
        go: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.ancestors.push(Level {
            name: name.into(),
            go: Rc::new(go),
        });
        self
    }

    fn split_off_middle(&mut self) -> Vec<Level> {
        if self.ancestors.len() < VISIBLE_LEVELS {
            Vec::new()
        } else {
            self.ancestors.split_off(1)
        }
    }
}

fn previous(index: usize, level: Level, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let go = level.go;
    ControlParts::new(
        ("level", index),
        Role::Link,
        level.name.clone(),
        radius::CONTROL,
    )
    .build(
        with_style(div(), text::BODY_MEDIUM),
        &Availability::Enabled,
        window,
        cx,
    )
    .flex()
    .items_center()
    .h(scaled(height::CONTROL))
    .px(scaled(space::S4))
    .rounded(scaled(radius::CONTROL))
    .text_color(to_hsla(theme.text.medium))
    .whitespace_nowrap()
    .hover(|element| element.bg(to_hsla(theme.background.control)))
    .child(level.name)
    .on_click(move |_, window, cx| go(window, cx))
    .into_any_element()
}

fn middle_menu(
    id: &ElementId,
    levels: Vec<Level>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let menu = window.use_keyed_state(part(id, "menu"), cx, |_, cx| {
        PopupMenu::new(MENU_NAME, [], cx)
    });
    let entries = levels.into_iter().map(|level| {
        let go = level.go;
        MenuEntry::from(MenuCommand::new(level.name).on_choose(move |window, cx| go(window, cx)))
    });
    menu.update(cx, |menu, _| menu.replace_entries(entries));
    let trigger = IconButton::new("middle-levels", Icon::Options, MENU_NAME)
        .on_click(PopupMenu::toggler(&menu));
    MenuAnchor::new(trigger, &menu).into_any_element()
}

impl RenderOnce for Breadcrumbs {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let hidden = self.split_off_middle();
        let mut levels: Vec<AnyElement> = self
            .ancestors
            .into_iter()
            .enumerate()
            .map(|(index, level)| previous(index, level, window, cx))
            .collect();
        if !hidden.is_empty() {
            levels.push(middle_menu(&self.id, hidden, window, cx));
        }
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label("Path")
            .flex()
            .items_center()
            .min_w_0()
            .children(levels.into_iter().flat_map(|level| {
                let arrow = Icon::Right.draw(theme.text.weak);
                [level, arrow.into_any_element()]
            }))
            .child(
                with_style(div(), text::LABEL_MEDIUM)
                    .id("current")
                    .role(Role::Label)
                    .aria_label(self.current.clone())
                    .min_w_0()
                    .px(scaled(space::S4))
                    .truncate()
                    .text_color(to_hsla(theme.text.strong))
                    .child(self.current),
            )
    }
}
