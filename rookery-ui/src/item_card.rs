use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, KeyboardButton,
    MouseButton, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::card_frame::CardChoice;
use crate::control::{Availability, ControlParts, State, part};
use crate::control_place::control_focus;
use crate::scale::scaled;
use crate::size;

const GROUP: &str = "card";

type Callback = Box<dyn Fn(&mut Window, &mut App)>;
type OnChoose = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ItemCard {
    id: ElementId,
    name: SharedString,
    format: SharedString,
    photo: AnyElement,
    badge: Option<SharedString>,
    state: State,
    actions: Vec<AnyElement>,
    on_choose: Option<OnChoose>,
    on_open: Option<Callback>,
}

impl ItemCard {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        format: impl Into<SharedString>,
        photo: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            format: format.into(),
            photo: photo.into_any_element(),
            badge: None,
            state: State::Normal,
            actions: Vec::new(),
            on_choose: None,
            on_open: None,
        }
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub fn action(mut self, button: impl IntoElement) -> Self {
        self.actions.push(button.into_any_element());
        self
    }

    pub fn on_choose(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Box::new(action));
        self
    }

    pub fn on_open(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Box::new(action));
        self
    }
}

fn asks_to_open(click: &ClickEvent) -> bool {
    match click {
        ClickEvent::Keyboard(key) => key.button == KeyboardButton::Enter,
        ClickEvent::Mouse(_) | ClickEvent::Touch(_) => click.click_count() == 2,
    }
}

pub(crate) fn badge(describe: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    with_style(div(), text::LABEL_SMALL)
        .flex()
        .flex_none()
        .items_center()
        .h(scaled(height::CHIP))
        .px(scaled(space::S8))
        .rounded(scaled(radius::CELL))
        .bg(to_hsla(theme.badge.background))
        .text_color(to_hsla(theme.badge.text))
        .child(describe)
}

pub(crate) fn action_bar(cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(scaled(space::S2))
        .p(scaled(space::S2))
        .rounded(scaled(radius::CONTROL))
        .bg(to_hsla(cx.theme().background.floating))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

pub(crate) fn top_corner(badge: Option<AnyElement>, actions: Option<AnyElement>) -> Div {
    let after_the_mark = 2.0 * size::CORNER_INSET + height::CHIP;
    div()
        .absolute()
        .top(scaled(size::CORNER_INSET))
        .right(scaled(size::CORNER_INSET))
        .left(scaled(after_the_mark))
        .flex()
        .flex_wrap_reverse()
        .justify_end()
        .items_end()
        .gap(scaled(space::S4))
        .children(actions)
        .children(badge)
}

impl RenderOnce for ItemCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let focus = control_focus(&self.id, window, cx);
        let by_keyboard = window.last_input_was_keyboard() && focus.contains_focused(window, cx);
        let active = self.state == State::Active;
        let name_color = if active {
            theme.accent_text
        } else {
            theme.text.strong
        };
        let photo = div()
            .relative()
            .w_full()
            .rounded(scaled(radius::CONTROL))
            .child(self.photo)
            .child(CardChoice::new(part(&self.id, "choice"), active))
            .child(top_corner(
                self.badge.map(|text| badge(text, cx).into_any_element()),
                (!self.actions.is_empty()).then(|| {
                    action_bar(cx)
                        .when(!by_keyboard, |actions| {
                            actions
                                .invisible()
                                .group_hover(GROUP, |actions| actions.visible())
                        })
                        .children(self.actions)
                        .into_any_element()
                }),
            ));
        let caption = with_style(div(), text::LABEL_SMALL)
            .flex()
            .gap(scaled(space::S8))
            .justify_between()
            .h(scaled(size::CAPTION_HEIGHT))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle()
                    .text_color(to_hsla(name_color))
                    .child(self.name.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(to_hsla(theme.text.weak))
                    .child(self.format.clone()),
            );
        let (on_choose, on_open) = (self.on_choose, self.on_open);
        ControlParts::new(
            self.id,
            Role::ListItem,
            format!("{}, {}", self.name, self.format),
            radius::CONTROL,
        )
        .build_with_focus(div(), &Availability::Enabled, &focus, window, cx)
        .group(GROUP)
        .aria_selected(active)
        .flex()
        .flex_col()
        .gap(scaled(space::S4))
        .child(photo)
        .child(caption)
        .on_click(move |click, window, cx| {
            if asks_to_open(click) {
                if let Some(open) = &on_open {
                    open(window, cx);
                }
            } else if let Some(select) = &on_choose {
                select(click, window, cx);
            }
        })
    }
}
