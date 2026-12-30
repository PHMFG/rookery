use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Render, Role, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Task, Toggled, Window, actions, canvas, div, px,
};
use rookery_tokens::{curve, duration, front, height, radius, space};

use crate::appearance::{ThemeExt, to_hsla};
use crate::control::{Availability, ControlParts, with_min_target};
use crate::editor::{Editor, EditorEvent};
use crate::icon::Icon;
use crate::keyboard::Close;
use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, still};
use crate::motion::front::in_band;
use crate::motion::painting::{grid_of, paint_cells};
use crate::motion::playback::Timeline;
use crate::scale::{UiScale, scaled};
use crate::size;
use crate::text_field::frame;
use crate::tooltip::Tooltip;

const MODE_NAME: &str = "Smart search";

actions!(search, [Find]);

pub(crate) fn register(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-f", Find, None)]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchBoxMode {
    Text,
    Smart,
}

impl SearchBoxMode {
    fn other(self) -> Self {
        match self {
            Self::Text => Self::Smart,
            Self::Smart => Self::Text,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Searched {
    pub text: SharedString,
    pub mode: SearchBoxMode,
}

pub struct SearchBox {
    editor: Entity<Editor>,
    mode: SearchBoxMode,
    sniff: Option<Timeline>,
    wait: Option<Task<()>>,
    _subscription: Subscription,
}

impl EventEmitter<Searched> for SearchBox {}

impl Focusable for SearchBox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl SearchBox {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let placeholder = placeholder.into();
        let editor = cx.new(|cx| {
            let mut editor = Editor::new("Search".into(), Role::SearchInput, cx);
            editor.set_placeholder(placeholder, cx);
            editor
        });
        let subscription = cx.subscribe(&editor, |search, _, event, cx| match event {
            EditorEvent::Changed => search.changed(cx),
            EditorEvent::Confirmed => search.search(cx),
        });
        Self {
            editor,
            mode: SearchBoxMode::Text,
            sniff: None,
            wait: None,
            _subscription: subscription,
        }
    }

    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.editor.read(cx).text()
    }

    pub fn mode(&self) -> SearchBoxMode {
        self.mode
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.focus_handle(cx);
        if focus.is_focused(window) {
            self.toggle_mode(cx);
        } else {
            focus.focus(window, cx);
            self.editor
                .update(cx, |editor, cx| editor.select_all(window, cx));
        }
    }

    fn toggle_mode(&mut self, cx: &mut Context<Self>) {
        self.mode = self.mode.other();
        cx.notify();
        if !self.text(cx).is_empty() {
            self.search(cx);
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.mode == SearchBoxMode::Text || self.text(cx).is_empty() {
            self.search(cx);
            return;
        }
        self.wait = Some(cx.spawn(async move |search, cx| {
            cx.background_executor().timer(size::SEARCH_DELAY).await;
            let _search_left = search.update(cx, Self::search);
        }));
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        self.wait = None;
        let sniffs = self.mode == SearchBoxMode::Smart && !self.text(cx).is_empty();
        self.sniff = (sniffs && !still(cx)).then(|| Timeline::new(duration::CONTENT, now(cx)));
        cx.emit(Searched {
            text: self.text(cx).to_owned().into(),
            mode: self.mode,
        });
    }

    fn on_close(&mut self, _: &Close, window: &mut Window, cx: &mut Context<Self>) {
        if self.text(cx).is_empty() {
            cx.propagate();
        } else {
            self.editor
                .update(cx, |editor, cx| editor.clear(window, cx));
        }
    }

    fn band(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let timeline = self.sniff.filter(|timeline| !timeline.finished(now(cx)))?;
        let band = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let now = now(cx);
                let route = grid_of(area, UiScale::of(window)).0 as f32 + 2.0 * front::MEDIUM;
                let middle = timeline.progress(curve::S, now) * route - front::MEDIUM;
                let color = cx.theme().background.control_hover;
                let lit = |cell: GridCell| {
                    in_band(cell.column as f32 + 0.5 - middle, cell, front::MEDIUM)
                };
                paint_cells(area, radius::CONTROL, color, lit, window);
                on_beat(timeline.next_tick(now), window, cx);
            },
        );
        Some(band.absolute().inset(px(0.0)))
    }

    fn mode_button(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active = self.mode == SearchBoxMode::Smart;
        let button = ControlParts::new("mode", Role::Button, MODE_NAME, radius::CELL)
            .inset_ring((size::MIN_TARGET - height::CHIP) / 2.0)
            .build(div(), &Availability::Enabled, window, cx)
            .aria_toggled(if active {
                Toggled::True
            } else {
                Toggled::False
            })
            .flex_none()
            .tooltip_show_delay(Tooltip::delay(cx))
            .tooltip(Tooltip::new(MODE_NAME).shortcut("⌘F").on_hover())
            .on_click(cx.listener(|search, _, _, cx| search.toggle_mode(cx)))
            .child(
                div()
                    .size(scaled(height::CHIP))
                    .rounded(scaled(radius::CELL))
                    .map(|button| {
                        if active {
                            button
                                .bg(to_hsla(theme.accent))
                                .child(Icon::Meaning.filled().draw(theme.on_accent))
                        } else {
                            button
                                .hover(|button| button.bg(to_hsla(theme.background.control_hover)))
                                .child(Icon::Meaning.draw(theme.text.medium))
                        }
                    }),
            );
        with_min_target(button, height::CHIP)
    }
}

impl Render for SearchBox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let focus = self.focus_handle(cx);
        let smart = self.mode == SearchBoxMode::Smart;
        let (icon, color) = if smart {
            (Icon::Meaning, theme.accent_text)
        } else {
            (Icon::Search, theme.text.medium)
        };
        frame(&focus, &Availability::Enabled, window, cx)
            .when(smart, |frame| frame.bg(to_hsla(theme.soft)))
            .when(!size::is_cramped(window), |frame| {
                frame.min_w(scaled(size::SEARCH_BOX_MIN))
            })
            .max_w(scaled(size::SEARCH_BOX_MAX))
            .px(scaled(space::S4))
            .on_action(cx.listener(Self::on_close))
            .children(self.band(cx))
            .child(icon.draw(color))
            .child(self.editor.clone())
            .child(self.mode_button(window, cx))
    }
}
