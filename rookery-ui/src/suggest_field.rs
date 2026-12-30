mod announced;

use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::{
    Action, AnyElement, App, AppContext, Bounds, Context, Div, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement, IntoElement, KeyBinding, KeyUpEvent, MouseButton, ParentElement,
    Pixels, Point, Render, Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Subscription, Window, canvas, div, point, px,
};
use rookery_tokens::{height, space, stroke};

use crate::appearance::{ThemeExt, to_hsla};
use crate::control::State;
use crate::editor::{Editor, Hanging};
use crate::keyboard::{Close, Confirm, Direction, neighbor};
use crate::layer::{Layer, Placement, room_beside, suspend};
use crate::motion::clock::now;
use crate::motion::entrance::fade_in;
use crate::popup_menu::{Scrollable, silent_row};
use crate::scale::{UiScale, scaled};
use crate::text_field::{TextField, TextFieldEvent};
use crate::unfold::{Unfold, surface};

const CONTEXT: &str = "SuggestField";
const VISIBLE_ROWS: usize = 8;
const MARGIN: f32 = space::S4 + stroke::THIN;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = suggest_field, no_json)]
struct MoveHighlight(Direction);

pub(crate) fn register(cx: &mut App) {
    cx.bind_keys(
        [("up", Direction::Previous), ("down", Direction::Next)].map(|(keys, direction)| {
            KeyBinding::new(
                keys,
                MoveHighlight(direction),
                Some("SuggestField > Editor"),
            )
        }),
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuggestionQuery {
    turn: u64,
    text: SharedString,
}

impl SuggestionQuery {
    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion<C> {
    key: C,
    name: SharedString,
    number: Option<u64>,
}

impl<C> Suggestion<C> {
    pub fn new(key: C, name: impl Into<SharedString>) -> Self {
        Self {
            key,
            name: name.into(),
            number: None,
        }
    }

    pub fn number(mut self, number: u64) -> Self {
        self.number = Some(number);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SuggestFieldEvent<C> {
    Changed(SuggestionQuery),
    Chosen(C),
    Confirmed(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Emphasis<C> {
    Nothing,
    At(C),
    LeftList,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Written,
    Chosen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Enter {
    Released,
    AlreadyHandled,
}

struct List<C> {
    options: Vec<Suggestion<C>>,
    unfold: Unfold,
    handle: ScrollHandle,
    show_highlight: bool,
}

pub struct SuggestField<C> {
    name: SharedString,
    field: Entity<TextField>,
    editor: Entity<Editor>,
    focus: FocusHandle,
    announced_text: SharedString,
    origin: Origin,
    turn: u64,
    waiting: bool,
    list: Option<List<C>>,
    highlight: Emphasis<C>,
    under_mouse: Option<C>,
    pressed: Option<C>,
    enter: Enter,
    _subscriptions: [Subscription; 3],
}

impl<C: Clone + PartialEq + 'static> EventEmitter<SuggestFieldEvent<C>> for SuggestField<C> {}

impl<C: 'static> Focusable for SuggestField<C> {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<C: Clone + PartialEq + 'static> SuggestField<C> {
    pub fn new(name: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = name.into();
        let field = cx.new(|cx| TextField::with_role(name.clone(), Role::EditableComboBox, cx));
        let editor = field.read(cx).editor().clone();
        let focus = editor.read(cx).focus().clone();
        let element = cx.weak_entity();
        editor.update(cx, |editor, _| {
            editor.hang(move |window, cx| {
                element
                    .update(cx, |element, cx| element.hanging(window, cx))
                    .ok()
                    .flatten()
            });
        });
        let subscriptions = [
            cx.observe(&editor, |element, _, cx| element.check_text(cx)),
            cx.subscribe(&field, |element, _, event, cx| match event {
                TextFieldEvent::Changed => {}
                TextFieldEvent::Confirmed => element.confirm_text(cx),
            }),
            cx.on_blur(&focus, window, |element, _, cx| {
                element.enter = Enter::Released;
                element.finish(cx);
            }),
        ];
        Self {
            name,
            field,
            editor,
            focus,
            announced_text: SharedString::default(),
            origin: Origin::Written,
            turn: 0,
            waiting: false,
            list: None,
            highlight: Emphasis::Nothing,
            under_mouse: None,
            pressed: None,
            enter: Enter::Released,
            _subscriptions: subscriptions,
        }
    }

    pub fn placeholder(self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.editor.update(cx, |editor, cx| {
            editor.set_placeholder(placeholder.into(), cx)
        });
        self
    }

    pub fn with_text(mut self, text: &str, cx: &mut Context<Self>) -> Self {
        self.set_text(text, cx);
        self
    }

    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.field.read(cx).text(cx)
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_text(text, cx));
        self.announced_text = self.text(cx).to_owned().into();
        self.origin = Origin::Written;
        self.finish(cx);
    }

    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.show_error(error, cx));
    }

    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.disable(reason, cx));
        self.finish(cx);
    }

    pub fn enable(&mut self, cx: &mut Context<Self>) {
        self.field.update(cx, TextField::enable);
    }

    pub fn suggest(
        &mut self,
        request: &SuggestionQuery,
        options: impl IntoIterator<Item = Suggestion<C>>,
        cx: &mut Context<Self>,
    ) {
        if !self.waiting || request.turn != self.turn {
            return;
        }
        let options: Vec<_> = options.into_iter().collect();
        if let Emphasis::At(key) = &self.highlight
            && position_of(&options, key).is_none()
        {
            self.highlight = Emphasis::LeftList;
        }
        self.under_mouse = None;
        self.list = match self.list.take() {
            _ if options.is_empty() => None,
            Some(before) => Some(List {
                options,
                show_highlight: true,
                ..before
            }),
            None => Some(List {
                options,
                unfold: Unfold::from(None, cx),
                handle: ScrollHandle::new(),
                show_highlight: true,
            }),
        };
        cx.notify();
    }

    fn check_text(&mut self, cx: &mut Context<Self>) {
        let editor = self.editor.read(cx);
        if editor.text() == self.announced_text.as_ref() {
            return;
        }
        let text = SharedString::from(editor.text().to_owned());
        let is_composing = editor.is_composing();
        self.discard_options();
        self.origin = Origin::Written;
        self.enter = Enter::Released;
        cx.notify();
        if is_composing {
            return;
        }
        if let Some(list) = &self.list {
            list.handle.set_offset(Point::default());
        }
        self.announced_text = text.clone();
        self.turn += 1;
        self.waiting = true;
        cx.emit(SuggestFieldEvent::Changed(SuggestionQuery {
            turn: self.turn,
            text,
        }));
    }

    fn confirm_text(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        self.enter = Enter::AlreadyHandled;
        if self.origin == Origin::Written {
            let text = self.text(cx).to_owned().into();
            cx.emit(SuggestFieldEvent::Confirmed(text));
        }
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        self.waiting = false;
        self.list = None;
        self.discard_options();
        cx.notify();
    }

    fn discard_options(&mut self) {
        self.highlight = Emphasis::Nothing;
        self.under_mouse = None;
        self.pressed = None;
    }

    fn select(&mut self, key: &C, cx: &mut Context<Self>) {
        let Some(option) = self.option(key) else {
            return;
        };
        self.set_text(&option.name, cx);
        self.origin = Origin::Chosen;
        cx.emit(SuggestFieldEvent::Chosen(option.key));
    }

    fn option(&self, key: &C) -> Option<Suggestion<C>> {
        let options = &self.list.as_ref()?.options;
        options.iter().find(|option| option.key == *key).cloned()
    }

    fn highlighted(&self) -> Option<usize> {
        match (&self.list, &self.highlight) {
            (Some(list), Emphasis::At(key)) => position_of(&list.options, key),
            _ => None,
        }
    }

    fn set_highlight(
        &mut self,
        MoveHighlight(direction): &MoveHighlight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.highlighted();
        let is_composing = self.editor.read(cx).is_composing();
        let Some(list) = self.list.as_mut().filter(|_| !is_composing) else {
            cx.propagate();
            return;
        };
        let total = list.options.len();
        if let Some(index) = neighbor(current, *direction, total, |_| true) {
            self.highlight = Emphasis::At(list.options[index].key.clone());
            self.under_mouse = None;
            list.show_highlight = true;
            cx.notify();
        }
    }

    fn on_confirm(&mut self, _: &Confirm, _window: &mut Window, cx: &mut Context<Self>) {
        if self.enter == Enter::AlreadyHandled {
            cx.stop_propagation();
            return;
        }
        match self.highlight.clone() {
            Emphasis::Nothing => return,
            Emphasis::At(key) => self.select(&key, cx),
            Emphasis::LeftList => self.highlight = Emphasis::Nothing,
        }
        self.enter = Enter::AlreadyHandled;
        cx.stop_propagation();
    }

    fn on_key_release(
        &mut self,
        event: &KeyUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "enter" {
            self.enter = Enter::Released;
        }
    }

    fn on_close(&mut self, _: &Close, _window: &mut Window, cx: &mut Context<Self>) {
        if self.list.is_none() {
            cx.propagate();
        }
        self.finish(cx);
    }

    fn hanging(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Hanging> {
        if !self.focus.is_focused(window) {
            self.list = None;
        }
        let total = self.list.as_ref()?.options.len();
        let element = cx.entity();
        let content = canvas(
            move |field, window, cx| {
                let mut list =
                    element.update(cx, |element, cx| element.list_beside(field, window, cx))?;
                list.prepaint_as_root(field.origin, field.size.map(Into::into), window, cx);
                Some(list)
            },
            |_, list, window, cx| {
                if let Some(mut list) = list {
                    list.paint(window, cx);
                }
            },
        );
        Some(Hanging {
            description: count_label(total),
            content: content.absolute().inset_0().into_any_element(),
        })
    }

    fn list_beside(
        &mut self,
        field: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let highlighted = self.highlighted();
        let list = self.list.as_mut()?;
        let scale = UiScale::of(window);
        let room = room_beside(field, window.viewport_size(), scale);
        let visible = visible_height(list.options.len(), room, scale);
        list.adjust_scroll(highlighted, visible, scale);
        let list = self.list.as_ref()?;
        let view = suspend(
            self.list_view(list, visible, window, cx),
            Placement::BelowSameWidth,
            Layer::PopupMenu,
        );
        let announced = window
            .is_a11y_active()
            .then(|| self.announced(list, visible, scale, cx));
        Some(
            div()
                .relative()
                .size_full()
                .child(view)
                .children(announced)
                .into_any_element(),
        )
    }

    fn list_view(
        &self,
        list: &List<C>,
        visible: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = UiScale::of(window);
        list.unfold.follow(list.options.len(), window, cx);
        let rows: Vec<_> = list
            .in_view(visible, scale)
            .map(|index| {
                let row = self.row(list, index, scale, cx);
                row.pr(padding(list.options.len(), visible, scale))
            })
            .collect();
        let sheet = div()
            .relative()
            .flex_none()
            .h(top_of(list.options.len(), scale))
            .children(rows)
            .into_any_element();
        surface(list.unfold, window, cx)
            .w_full()
            .h(visible + scale.draw(2.0 * MARGIN))
            .capture_any_mouse_down(cx.listener(|element, _, _, _| element.pressed = None))
            .on_mouse_down_out(cx.listener(|element, _, _, cx| element.finish(cx)))
            .child(
                Scrollable::new("suggestions", vec![sheet])
                    .with_handle(&list.handle)
                    .silent(),
            )
    }

    fn row(
        &self,
        list: &List<C>,
        index: usize,
        scale: UiScale,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let option = &list.options[index];
        let painted = match &self.highlight {
            Emphasis::At(key) => Some(key),
            Emphasis::Nothing | Emphasis::LeftList => self.under_mouse.as_ref(),
        };
        let painted = painted == Some(&option.key);
        let tones = cx.theme().text;
        let number_color = if painted { tones.medium } else { tones.weak };
        let content = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(scaled(space::S8))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(option.name.clone()),
            )
            .children(option.number.map(|number| {
                div()
                    .flex_none()
                    .text_color(to_hsla(number_color))
                    .child(number.to_string())
            }));
        let [walk, leave, press, release] = [(); 4].map(|()| option.key.clone());
        silent_row(("suggestion", index), State::from(painted), cx)
            .absolute()
            .top(top_of(index, scale))
            .left_0()
            .right_0()
            .child(fade_in(content, list.unfold.row_arrival(index, now(cx))))
            .on_mouse_move(cx.listener(move |element, _, _, cx| {
                element.mouse_over(Some(&walk), cx);
            }))
            .on_hover(cx.listener(move |element, entered, _, cx| {
                if !entered && element.under_mouse.as_ref() == Some(&leave) {
                    element.mouse_over(None, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |element, _, _, _| element.pressed = Some(press.clone())),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |element, _, _, cx| {
                    if element.pressed.take() == Some(release.clone()) {
                        element.select(&release, cx);
                    }
                }),
            )
    }

    fn mouse_over(&mut self, hovered: Option<&C>, cx: &mut Context<Self>) {
        if self.under_mouse.as_ref() != hovered {
            self.under_mouse = hovered.cloned();
            cx.notify();
        }
    }
}

impl<C> List<C> {
    fn in_view(&self, visible: Pixels, scale: UiScale) -> Range<usize> {
        let row = height::CONTROL;
        let top = scale.points(-self.handle.offset().y);
        let first = (top / row).floor().max(0.0) as usize;
        let after = ((top + scale.points(visible)) / row).ceil().max(0.0) as usize;
        first.min(self.options.len())..after.min(self.options.len())
    }

    fn adjust_scroll(&mut self, highlighted: Option<usize>, visible: Pixels, scale: UiScale) {
        let top_of = |index| top_of(index, scale);
        let leftover = (top_of(self.options.len()) - visible).max(px(0.0));
        let top = -self.handle.offset().y;
        let top = match highlighted.filter(|_| self.show_highlight) {
            Some(index) => top.min(top_of(index)).max(top_of(index + 1) - visible),
            None => top,
        };
        self.show_highlight = false;
        self.handle
            .set_offset(point(px(0.0), -top.clamp(px(0.0), leftover)));
    }
}

fn position_of<C: PartialEq>(options: &[Suggestion<C>], key: &C) -> Option<usize> {
    options.iter().position(|option| option.key == *key)
}

fn count_label(total: usize) -> SharedString {
    match total {
        1 => "1 suggestion".into(),
        total => format!("{total} suggestions").into(),
    }
}

fn padding(total: usize, visible: Pixels, scale: UiScale) -> Pixels {
    let scrolls = top_of(total, scale) > visible;
    scale.draw(if scrolls { space::S16 } else { space::S8 })
}

fn top_of(index: usize, scale: UiScale) -> Pixels {
    scale.draw(height::CONTROL) * index as f32
}

fn visible_height(total: usize, room: Pixels, scale: UiScale) -> Pixels {
    let fitting = (room - scale.draw(2.0 * MARGIN)) / scale.draw(height::CONTROL);
    top_of(
        total.min(VISIBLE_ROWS).min(fitting.max(1.0) as usize),
        scale,
    )
}

impl<C: Clone + PartialEq + 'static> Render for SuggestField<C> {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .when(self.list.is_some(), |root| root.key_context(CONTEXT))
            .w_full()
            .on_action(cx.listener(Self::set_highlight))
            .on_action(cx.listener(Self::on_close))
            .capture_action(cx.listener(Self::on_confirm))
            .on_key_up(cx.listener(Self::on_key_release))
            .child(self.field.clone())
    }
}

#[cfg(test)]
mod tests {
    use gpui::{EntityInputHandler, TestAppContext, VisualTestContext};
    use rookery_tokens::{Brand, ColorMode};

    use super::*;
    use crate::scroll_bar;

    type Subject = Entity<SuggestField<usize>>;

    fn focused_field(cx: &mut TestAppContext) -> (Subject, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("the fonts come with the package");
        cx.add_window_view(|window, cx| {
            let element = SuggestField::new("Subject", window, cx);
            element.focus.focus(window, cx);
            element
        })
    }

    #[gpui::test]
    fn half_an_accent_does_not_ask_for_options(cx: &mut TestAppContext) {
        let (element, cx) = focused_field(cx);
        let editor = element.read_with(cx, |element, _| element.editor.clone());
        let compose = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                editor.update(cx, |editor, cx| {
                    editor.replace_and_mark_text_in_range(None, "~", Some(1..1), window, cx);
                });
            });
        };
        let notified = |cx: &mut VisualTestContext| {
            element.read_with(cx, |element, _| {
                (element.turn, element.announced_text.to_string())
            })
        };
        cx.simulate_input("p");
        compose(cx);
        assert_eq!(notified(cx), (1, "p".to_owned()));
        cx.simulate_input("ã");
        assert_eq!(notified(cx), (2, "pã".to_owned()));
        compose(cx);
        cx.update(|window, cx| editor.update(cx, |editor, cx| editor.unmark_text(window, cx)));
        assert_eq!(notified(cx), (3, "pã~".to_owned()));
    }

    #[test]
    fn number_moves_aside_only_when_there_is_a_scroll_bar() {
        let visible = top_of(VISIBLE_ROWS, UiScale::default());
        assert_eq!(
            padding(VISIBLE_ROWS, visible, UiScale::default()),
            px(space::S8)
        );
        assert!(padding(VISIBLE_ROWS + 1, visible, UiScale::default()) > px(scroll_bar::WIDTH));
    }

    struct AtHeight {
        element: Subject,
        descent: Pixels,
    }

    impl Render for AtHeight {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(240.0))
                .pt(self.descent)
                .child(self.element.clone())
        }
    }

    #[gpui::test]
    fn the_list_opens_on_the_side_with_more_room_and_never_over_the_field(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("the fonts come with the package");
        for (descent, below, rows) in [
            (0.0, true, 8),
            (40.0, true, 7),
            (150.0, false, 4),
            (260.0, false, 8),
        ] {
            let mut kept = None;
            let (_, cx) = cx.add_window_view(|window, cx| {
                let element = cx.new(|cx| SuggestField::new("Subject", window, cx));
                element.read(cx).focus.clone().focus(window, cx);
                kept = Some(element.clone());
                let descent = px(descent);
                AtHeight { element, descent }
            });
            let element = kept.expect("the field was built");
            cx.simulate_resize(gpui::size(px(400.0), px(300.0)));
            cx.simulate_input("a");
            element.update(cx, |element, cx| {
                let (turn, text) = (element.turn, element.announced_text.clone());
                let options = (0..20).map(|key| Suggestion::new(key, "option"));
                element.suggest(&SuggestionQuery { turn, text }, options, cx);
            });
            cx.run_until_parked();
            let field = Bounds::new(
                point(px(0.0), px(descent)),
                gpui::size(px(240.0), px(height::CONTROL)),
            );
            let list = element.read_with(cx, |element, _| {
                let list = element.list.as_ref().expect("the list opened");
                list.handle.bounds().dilate(px(MARGIN))
            });
            if below {
                assert!(list.top() >= field.bottom(), "{descent}: {list:?}");
            } else {
                assert!(list.bottom() <= field.top(), "{descent}: {list:?}");
            }
            assert!(list.top() >= px(0.0) && list.bottom() <= px(300.0));
            assert_eq!(
                list.size.height - px(2.0 * MARGIN),
                top_of(rows, UiScale::default()),
                "{descent}"
            );
        }
    }

    #[gpui::test]
    fn the_list_is_as_tall_as_its_options_up_to_eight(cx: &mut TestAppContext) {
        let (element, cx) = focused_field(cx);
        for (letter, total, rows) in [("a", 3, 3), ("b", 8, 8), ("c", 9, 8)] {
            cx.simulate_input(letter);
            element.update(cx, |element, cx| {
                let (turn, text) = (element.turn, element.announced_text.clone());
                let options = (0..total).map(|key| Suggestion::new(key, "option"));
                element.suggest(&SuggestionQuery { turn, text }, options, cx);
            });
            cx.run_until_parked();
            element.read_with(cx, |element, _| {
                let handle = &element.list.as_ref().expect("the list opened").handle;
                assert_eq!(
                    handle.bounds().size.height,
                    top_of(rows, UiScale::default())
                );
                assert_eq!(
                    handle.max_offset().y,
                    top_of(total - rows, UiScale::default())
                );
            });
        }
    }
}
