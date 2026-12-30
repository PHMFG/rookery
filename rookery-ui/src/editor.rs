use std::ops::Range;
use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, Action, AnyElement, App, AvailableSpace, Bounds, ClipboardItem, ContentMask,
    Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, GlobalElementId, InspectorElementId, InteractiveElement,
    IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Render, Role, ScrollHandle, SharedString, Size,
    StatefulInteractiveElement, Style, Styled, TextRun, UTF16Selection, UnderlineStyle, Window,
    actions, div, fill, point, px, relative, size,
};
use rookery_tokens::{Color, space, stroke, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::Availability;
use crate::editing::{Editing, Extent, Rows, Target};
use crate::keyboard::Confirm;
use crate::scale::{UiScale, scaled};
use crate::shaped_text::{Lettering, ShapedText};

const CONTEXT: &str = "Editor";
const PARAGRAPHS_CONTEXT: &str = "Editor Paragraphs";
const MULTILINE_CONTEXT: &str = "Editor && Paragraphs";

actions!(
    editor,
    [SelectAll, CopyText, CutText, PasteText, Undo, Redo]
);

actions!(paragraphs, [NewLine]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Above,
    Below,
    LineStart,
    LineEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = paragraphs, no_json)]
struct ScreenMove {
    step: Step,
    extent: Extent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = paragraphs, no_json)]
struct ScreenDelete {
    step: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = editor, no_json)]
struct Walk {
    target: Target,
    extent: Extent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = editor, no_json)]
struct Delete {
    target: Target,
}

pub(crate) fn register(cx: &mut App) {
    for (move_to, extend, target) in [
        ("left", "shift-left", Target::PreviousLetter),
        ("right", "shift-right", Target::NextLetter),
        ("alt-left", "alt-shift-left", Target::PreviousWord),
        ("alt-right", "alt-shift-right", Target::NextWord),
        ("cmd-left", "cmd-shift-left", Target::Start),
        ("cmd-right", "cmd-shift-right", Target::End),
        ("up", "shift-up", Target::Start),
        ("down", "shift-down", Target::End),
        ("home", "shift-home", Target::Start),
        ("end", "shift-end", Target::End),
        ("ctrl-a", "ctrl-shift-a", Target::Start),
        ("ctrl-e", "ctrl-shift-e", Target::End),
        ("ctrl-b", "ctrl-shift-b", Target::PreviousLetter),
        ("ctrl-f", "ctrl-shift-f", Target::NextLetter),
    ] {
        cx.bind_keys(
            [(move_to, Extent::Move), (extend, Extent::Extend)].map(|(keys, extent)| {
                KeyBinding::new(keys, Walk { target, extent }, Some(CONTEXT))
            }),
        );
    }
    for (keys, target) in [
        ("backspace", Target::PreviousLetter),
        ("shift-backspace", Target::PreviousLetter),
        ("ctrl-h", Target::PreviousLetter),
        ("delete", Target::NextLetter),
        ("ctrl-d", Target::NextLetter),
        ("alt-backspace", Target::PreviousWord),
        ("alt-delete", Target::NextWord),
        ("cmd-backspace", Target::Start),
        ("ctrl-k", Target::End),
    ] {
        cx.bind_keys([KeyBinding::new(keys, Delete { target }, Some(CONTEXT))]);
    }
    cx.bind_keys([
        KeyBinding::new("cmd-a", SelectAll, Some(CONTEXT)),
        KeyBinding::new("cmd-c", CopyText, Some(CONTEXT)),
        KeyBinding::new("cmd-x", CutText, Some(CONTEXT)),
        KeyBinding::new("cmd-v", PasteText, Some(CONTEXT)),
        KeyBinding::new("cmd-z", Undo, Some(CONTEXT)),
        KeyBinding::new("cmd-shift-z", Redo, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm, Some(CONTEXT)),
    ]);
    register_multiline(cx);
}

fn register_multiline(cx: &mut App) {
    for (move_to, extend, step) in [
        ("up", "shift-up", Step::Above),
        ("down", "shift-down", Step::Below),
        ("home", "shift-home", Step::LineStart),
        ("end", "shift-end", Step::LineEnd),
        ("cmd-left", "cmd-shift-left", Step::LineStart),
        ("cmd-right", "cmd-shift-right", Step::LineEnd),
        ("ctrl-a", "ctrl-shift-a", Step::LineStart),
        ("ctrl-e", "ctrl-shift-e", Step::LineEnd),
    ] {
        cx.bind_keys(
            [(move_to, Extent::Move), (extend, Extent::Extend)].map(|(keys, extent)| {
                KeyBinding::new(keys, ScreenMove { step, extent }, Some(MULTILINE_CONTEXT))
            }),
        );
    }
    for (move_to, extend, target) in [
        ("cmd-up", "cmd-shift-up", Target::Start),
        ("cmd-down", "cmd-shift-down", Target::End),
    ] {
        cx.bind_keys(
            [(move_to, Extent::Move), (extend, Extent::Extend)].map(|(keys, extent)| {
                KeyBinding::new(keys, Walk { target, extent }, Some(MULTILINE_CONTEXT))
            }),
        );
    }
    for (keys, step) in [
        ("cmd-backspace", Step::LineStart),
        ("ctrl-k", Step::LineEnd),
    ] {
        cx.bind_keys([KeyBinding::new(
            keys,
            ScreenDelete { step },
            Some(MULTILINE_CONTEXT),
        )]);
    }
    cx.bind_keys([
        KeyBinding::new("enter", NewLine, Some(MULTILINE_CONTEXT)),
        KeyBinding::new("shift-enter", NewLine, Some(MULTILINE_CONTEXT)),
        KeyBinding::new("cmd-enter", Confirm, Some(MULTILINE_CONTEXT)),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditorEvent {
    Changed,
    Confirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mouse {
    Released,
    Selecting,
}

struct Drawing {
    text: ShapedText,
    area: Bounds<Pixels>,
}

pub(crate) struct Hanging {
    pub content: AnyElement,
    pub description: SharedString,
}

type OnHang = Rc<dyn Fn(&mut Window, &mut App) -> Option<Hanging>>;

pub(crate) struct Editor {
    focus: FocusHandle,
    role: Role,
    name: SharedString,
    description: Option<SharedString>,
    placeholder: SharedString,
    editing: Editing,
    rows: Rows,
    availability: Availability,
    mouse: Mouse,
    indent: Pixels,
    column: Option<Pixels>,
    scroll: ScrollHandle,
    follow_cursor: bool,
    drawing: Option<Drawing>,
    on_hang: Option<OnHang>,
}

impl EventEmitter<EditorEvent> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Editor {
    pub fn new(name: SharedString, role: Role, cx: &mut Context<Self>) -> Self {
        Self::with_rows(name, role, Rows::Single, cx)
    }

    pub fn with_rows(name: SharedString, role: Role, rows: Rows, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            role,
            name,
            description: None,
            placeholder: SharedString::default(),
            editing: Editing::new("", rows),
            rows,
            availability: Availability::Enabled,
            mouse: Mouse::Released,
            indent: Pixels::ZERO,
            column: None,
            scroll: ScrollHandle::new(),
            follow_cursor: false,
            drawing: None,
            on_hang: None,
        }
    }

    pub fn hang(&mut self, content: impl Fn(&mut Window, &mut App) -> Option<Hanging> + 'static) {
        self.on_hang = Some(Rc::new(content));
    }

    pub fn is_composing(&self) -> bool {
        self.editing.composition().is_some()
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    pub fn text(&self) -> &str {
        self.editing.text()
    }

    pub fn set_placeholder(&mut self, placeholder: SharedString, cx: &mut Context<Self>) {
        self.placeholder = placeholder;
        cx.notify();
    }

    pub fn set_description(&mut self, description: Option<SharedString>, cx: &mut Context<Self>) {
        self.description = description;
        cx.notify();
    }

    pub fn set_availability(&mut self, availability: Availability, cx: &mut Context<Self>) {
        self.availability = availability;
        cx.notify();
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.editing.text() != text {
            self.editing = Editing::new(text, self.rows);
            cx.notify();
        }
    }

    pub fn clear(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.editing.select_all();
        self.editing.delete(Target::Start);
        self.changed(window, cx);
    }

    pub fn select_all(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.editing.select_all();
        self.moved(window, cx);
    }

    fn changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.column = None;
        self.follow_cursor = true;
        window.notify_text_input_changed(&self.focus);
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }

    fn moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.follow_cursor = true;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn walk(&mut self, action: &Walk, window: &mut Window, cx: &mut Context<Self>) {
        self.column = None;
        self.editing.move_cursor(action.target, action.extent);
        self.moved(window, cx);
    }

    fn screen_destination(&mut self, step: Step) -> Option<usize> {
        let text = &self.drawing.as_ref()?.text;
        let cursor = self.editing.cursor();
        let place = text.position_of(cursor);
        let column = self.column.unwrap_or(place.x);
        let destination = match step {
            Step::LineStart => text.on_same_line(cursor).start,
            Step::LineEnd => text.on_same_line(cursor).end,
            Step::Above if place.y <= Pixels::ZERO => 0,
            Step::Above => text.index_at(point(column, place.y - text.line_height())),
            Step::Below if place.y + text.line_height() * 1.5 > text.size().height => {
                self.editing.text().len()
            }
            Step::Below => text.index_at(point(column, place.y + text.line_height())),
        };
        self.column = matches!(step, Step::Above | Step::Below).then_some(column);
        Some(destination)
    }

    fn move_on_screen(&mut self, action: &ScreenMove, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(destination) = self.screen_destination(action.step) {
            self.editing.move_cursor_to(destination, action.extent);
            self.moved(window, cx);
        }
    }

    fn delete_on_screen(
        &mut self,
        action: &ScreenDelete,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing.selection().is_empty()
            && let Some(destination) = self.screen_destination(action.step)
        {
            self.editing.move_cursor_to(destination, Extent::Extend);
        }
        let direction = match action.step {
            Step::Above | Step::LineStart => Target::PreviousLetter,
            Step::Below | Step::LineEnd => Target::NextLetter,
        };
        self.editing.delete(direction);
        self.changed(window, cx);
    }

    fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        self.editing.write(None, "\n");
        self.changed(window, cx);
    }

    fn delete(&mut self, action: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.editing.delete(action.target);
        self.changed(window, cx);
    }

    fn on_select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all(window, cx);
    }

    fn copy(&mut self, _: &CopyText, _window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.editing.selected();
        if !selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(selected.to_owned()));
        }
    }

    fn cut(&mut self, _: &CutText, window: &mut Window, cx: &mut Context<Self>) {
        self.copy(&CopyText, window, cx);
        if !self.editing.selected().is_empty() {
            self.editing.paste("");
            self.changed(window, cx);
        }
    }

    fn paste(&mut self, _: &PasteText, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.editing.paste(&text);
            self.changed(window, cx);
        }
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.undo() {
            self.changed(window, cx);
        }
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.redo() {
            self.changed(window, cx);
        }
    }

    fn confirm(&mut self, _: &Confirm, _window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(EditorEvent::Confirmed);
        cx.propagate();
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.position_at(event.position);
        self.column = None;
        match (event.click_count, event.modifiers.shift) {
            (2, _) => self.editing.select_word(position),
            (3.., _) => self.editing.select_all(),
            (_, true) => self.editing.move_cursor_to(position, Extent::Extend),
            (_, false) => self.editing.move_cursor_to(position, Extent::Move),
        }
        self.mouse = Mouse::Selecting;
        self.moved(window, cx);
    }

    fn drag(&mut self, to: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let position = self.position_at(to);
        self.editing.move_cursor_to(position, Extent::Extend);
        self.moved(window, cx);
    }

    fn position_at(&self, cursor_point: Point<Pixels>) -> usize {
        self.drawing.as_ref().map_or(0, |drawing| {
            let inside = cursor_point - drawing.area.origin + point(self.indent, Pixels::ZERO);
            drawing.text.index_at(inside).min(self.editing.text().len())
        })
    }

    fn follow_cursor(
        &mut self,
        text: &ShapedText,
        area: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let cursor = text.position_of(self.editing.cursor());
        if self.rows == Rows::Multiple {
            if std::mem::take(&mut self.follow_cursor) {
                self.scroll_to_cursor(area.top() + cursor.y, text.line_height(), cx);
            }
            return;
        }
        if !self.focus.is_focused(window) {
            self.indent = Pixels::ZERO;
            return;
        }
        let stroke = UiScale::of(window).draw(stroke::BRAND);
        let max = (text.size().width + stroke - area.size.width).max(Pixels::ZERO);
        self.indent = self
            .indent
            .max(cursor.x + stroke - area.size.width)
            .min(cursor.x)
            .clamp(Pixels::ZERO, max);
    }

    fn scroll_to_cursor(&self, top: Pixels, height: Pixels, cx: &mut Context<Self>) {
        let view = self.scroll.bounds();
        let missing = if top < view.top() {
            view.top() - top
        } else {
            (view.bottom() - top - height).min(Pixels::ZERO)
        };
        if missing != Pixels::ZERO && view.size.height > Pixels::ZERO {
            let current = self.scroll.offset();
            self.scroll
                .set_offset(point(current.x, current.y + missing));
            cx.notify();
        }
    }

    fn shape_text(
        &self,
        width: Pixels,
        letter: &Lettering,
        window: &Window,
        cx: &App,
    ) -> ShapedText {
        let theme = cx.theme();
        let empty = self.editing.text().is_empty();
        let content = if empty {
            self.placeholder.clone()
        } else {
            SharedString::from(self.editing.text().to_owned())
        };
        let runs = if empty {
            vec![run(content.len(), theme.text.weak, letter)]
        } else {
            self.runs(letter, window, cx)
        };
        let wrap = match self.rows {
            Rows::Single => None,
            Rows::Multiple => Some((width - UiScale::of(window).draw(stroke::BRAND)).max(px(1.0))),
        };
        ShapedText::new(content, &runs, wrap, letter, window)
    }

    fn runs(&self, letter: &Lettering, window: &Window, cx: &App) -> Vec<TextRun> {
        let theme = cx.theme();
        let selected = self.editing.selection();
        let composed = self.editing.composition().unwrap_or_default();
        let mut cuts = vec![
            0,
            selected.start,
            selected.end,
            composed.start,
            composed.end,
            self.editing.text().len(),
        ];
        cuts.sort_unstable();
        cuts.dedup();
        cuts.windows(2)
            .map(|truncation| {
                let color = if selected.contains(&truncation[0]) && window.is_window_active() {
                    theme.on_accent
                } else {
                    theme.text.strong
                };
                let mut run = run(truncation[1] - truncation[0], color, letter);
                if composed.contains(&truncation[0]) {
                    run.underline = Some(UnderlineStyle {
                        color: Some(to_hsla(color)),
                        thickness: UiScale::of(window).draw(stroke::THIN),
                        wavy: false,
                    });
                }
                run
            })
            .collect()
    }
}

fn run(size: usize, color: Color, letter: &Lettering) -> TextRun {
    TextRun {
        len: size,
        font: letter.font.clone(),
        color: to_hsla(color),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.editing.range_from_utf16(&range);
        adjusted.replace(self.editing.range_in_utf16(&range));
        Some(self.editing.text()[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.editing.range_in_utf16(&self.editing.selection()),
            reversed: self.editing.cursor_at_start(),
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.editing
            .composition()
            .map(|range| self.editing.range_in_utf16(&range))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.editing.finish_composition();
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let only_control_chars = !text.is_empty() && text.chars().all(char::is_control);
        if only_control_chars || !self.availability.is_enabled() {
            return;
        }
        let range = range.map(|range| self.editing.range_from_utf16(&range));
        self.editing.write(range, text);
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.availability.is_enabled() {
            return;
        }
        let range = range.map(|range| self.editing.range_from_utf16(&range));
        self.editing.compose(range, text, selected);
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        area: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let text = &self.drawing.as_ref()?.text;
        let range = self.editing.range_from_utf16(&range);
        let start = area.origin - point(self.indent, Pixels::ZERO);
        let first = text
            .highlights(&range, area.size.width)
            .into_iter()
            .next()?;
        Some(first + start)
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let position = self.position_at(point);
        Some(self.editing.range_in_utf16(&(0..position)).end)
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing.select(self.editing.range_from_utf16(&range));
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let all = 0..self.editing.text().len();
        Some(self.editing.range_in_utf16(&all).end)
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.availability.is_enabled()
    }
}

fn join(phrase: Option<SharedString>, other: Option<SharedString>) -> Option<SharedString> {
    match (phrase, other) {
        (Some(phrase), Some(other)) => Some(format!("{phrase} {other}").into()),
        (phrase, other) => phrase.or(other),
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hanging = self.on_hang.clone().map(|on_hang| on_hang(window, cx));
        let is_open = hanging.as_ref().map(Option::is_some);
        let (content, count) = hanging
            .flatten()
            .map(|hanging| (hanging.content, hanging.description))
            .unzip();
        let description = join(self.description.clone(), count);
        let editor = with_style(div(), text::BODY_MEDIUM)
            .id("editor")
            .role(self.role)
            .aria_label(self.name.clone())
            .aria_value(self.editing.text().to_owned())
            .aria_placeholder(self.placeholder.clone())
            .when_some(description, |element, description| {
                element.aria_description(description)
            })
            .when_some(is_open, |element, is_open| element.aria_expanded(is_open))
            .flex()
            .flex_1()
            .min_w_0()
            .px(scaled(space::S8))
            .map(|element| match self.rows {
                Rows::Single => element.h_full().items_center(),
                Rows::Multiple => element
                    .py(scaled(space::S4))
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll(),
            })
            .child(Sheet {
                editor: cx.entity(),
                rows: self.rows,
            })
            .children(content);
        if !self.availability.is_enabled() {
            return editor.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
        }
        let context = match self.rows {
            Rows::Single => CONTEXT,
            Rows::Multiple => PARAGRAPHS_CONTEXT,
        };
        editor
            .key_context(context)
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::walk))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::confirm))
            .when(self.rows == Rows::Multiple, |element| {
                element
                    .on_action(cx.listener(Self::move_on_screen))
                    .on_action(cx.listener(Self::delete_on_screen))
                    .on_action(cx.listener(Self::new_line))
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_a11y_action(AccessibleAction::SetValue, {
                let editor = cx.entity();
                move |value, window, cx| {
                    if let Some(ActionData::Value(text)) = value {
                        editor.update(cx, |editor, cx| {
                            editor.editing.select_all();
                            editor.editing.paste(text);
                            editor.changed(window, cx);
                        });
                    }
                }
            })
    }
}

struct Sheet {
    editor: Entity<Editor>,
    rows: Rows,
}

impl Element for Sheet {
    type RequestLayoutState = ();
    type PrepaintState = ShapedText;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        if self.rows == Rows::Single {
            style.size.height = window.line_height().into();
            return (window.request_layout(style, [], cx), ());
        }
        let (editor, letter) = (self.editor.clone(), Lettering::current(window));
        let measure = move |known: Size<Option<Pixels>>,
                            enabled: Size<AvailableSpace>,
                            window: &mut Window,
                            cx: &mut App| {
            let width = known.width.unwrap_or(match enabled.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => Pixels::MAX,
            });
            let text = editor.read(cx).shape_text(width, &letter, window, cx);
            size(width, text.size().height)
        };
        style.flex_shrink = 0.0;
        (window.request_measured_layout(style, measure), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _request: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> ShapedText {
        let letter = Lettering::current(window);
        let text = self
            .editor
            .read(cx)
            .shape_text(area.size.width, &letter, window, cx);
        self.editor.update(cx, |editor, cx| {
            editor.follow_cursor(&text, area, window, cx);
            editor.drawing = Some(Drawing {
                text: text.clone(),
                area,
            });
        });
        text
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _request: &mut (),
        text: &mut ShapedText,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.editor.read(cx).focus.clone();
        if focus.is_focused(window) {
            let entry = ElementInputHandler::new(area, self.editor.clone());
            window.handle_input(&focus, entry, cx);
        }
        self.follow_mouse(window, cx);
        window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
            self.paint_surface(area, text, &focus, window, cx);
        });
    }
}

impl Sheet {
    fn paint_surface(
        &self,
        area: Bounds<Pixels>,
        text: &ShapedText,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = cx.theme();
        let editor = self.editor.read(cx);
        let start = area.origin - point(editor.indent, Pixels::ZERO);
        let selected = editor.editing.selection();
        let cursor = if editor.editing.text().is_empty() {
            area.origin
        } else {
            start + text.position_of(editor.editing.cursor())
        };
        if !selected.is_empty() {
            let color = if window.is_window_active() {
                theme.accent
            } else {
                theme.border.subtle
            };
            for range in text.highlights(&selected, area.size.width + editor.indent) {
                window.paint_quad(fill(range + start, to_hsla(color)));
            }
        }
        text.paint(start, window, cx);
        if focus.is_focused(window) && window.is_window_active() && selected.is_empty() {
            let stroke = Bounds::new(
                point(cursor.x.floor(), cursor.y),
                size(UiScale::of(window).draw(stroke::BRAND), text.line_height()),
            );
            window.paint_quad(fill(stroke, to_hsla(theme.accent_text)));
        }
    }

    fn follow_mouse(&self, window: &mut Window, cx: &App) {
        if self.editor.read(cx).mouse == Mouse::Released {
            return;
        }
        let editor = self.editor.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                editor.update(cx, |editor, cx| {
                    editor.drag(event.position, window, cx);
                });
            }
        });
        let editor = self.editor.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase.bubble() {
                editor.update(cx, |editor, cx| {
                    editor.mouse = Mouse::Released;
                    cx.notify();
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};
    use rookery_tokens::{Brand, ColorMode};

    use super::*;

    fn focused(cx: &mut TestAppContext) -> (Entity<Editor>, &mut VisualTestContext) {
        cx.update(|cx| {
            crate::init(cx, Brand::NEUTRAL, ColorMode::Light)
                .expect("the fonts come with the package");
        });
        cx.add_window_view(|window, cx| {
            let editor = Editor::new("Name".into(), Role::TextInput, cx);
            editor.focus.focus(window, cx);
            editor
        })
    }

    #[gpui::test]
    fn tilde_and_letter_become_a_single_letter_and_one_undo_step(cx: &mut TestAppContext) {
        let (editor, cx) = focused(cx);
        cx.simulate_input("p");
        editor.update_in(cx, |editor, window, cx| {
            editor.replace_and_mark_text_in_range(None, "~", Some(1..1), window, cx);
            assert_eq!(editor.text(), "p~");
            assert_eq!(editor.marked_text_range(window, cx), Some(1..2));
            editor.replace_text_in_range(None, "ã", window, cx);
            assert_eq!(editor.marked_text_range(window, cx), None);
        });
        cx.simulate_input("o");
        editor.read_with(cx, |editor, _| assert_eq!(editor.text(), "pão"));
        cx.simulate_keystrokes("cmd-z");
        editor.read_with(cx, |editor, _| assert!(!editor.text().contains('~')));
    }

    #[gpui::test]
    fn an_abandoned_composition_leaves_no_trace(cx: &mut TestAppContext) {
        let (editor, cx) = focused(cx);
        editor.update_in(cx, |editor, window, cx| {
            editor.replace_and_mark_text_in_range(None, "に", Some(1..1), window, cx);
            editor.replace_and_mark_text_in_range(None, "にほ", Some(2..2), window, cx);
            assert_eq!(editor.text(), "にほ");
            editor.replace_and_mark_text_in_range(None, "", Some(0..0), window, cx);
            assert_eq!(editor.text(), "");
            assert_eq!(editor.marked_text_range(window, cx), None);
        });
    }

    #[gpui::test]
    fn suggestions_window_opens_below_the_text_being_composed(cx: &mut TestAppContext) {
        let (editor, cx) = focused(cx);
        cx.simulate_input("ab");
        editor.update_in(cx, |editor, window, cx| {
            let area = editor.drawing.as_ref().map(|drawing| drawing.area);
            let area = area.expect("the line has already been drawn");
            let letter = editor
                .bounds_for_range(1..2, area, window, cx)
                .expect("the letter has a place");
            assert!(letter.left() > area.left());
            assert!(letter.size.width > Pixels::ZERO);
            let found = editor.character_index_for_point(letter.origin, window, cx);
            assert_eq!(found, Some(1));
        });
    }

    #[gpui::test]
    fn long_text_scrolls_to_keep_the_cursor_in_view(cx: &mut TestAppContext) {
        let (editor, cx) = focused(cx);
        cx.simulate_resize(size(px(100.0), px(40.0)));
        cx.simulate_input("abcdefghijklmnopqrstuvwxyz");
        cx.run_until_parked();
        editor.read_with(cx, |editor, _| assert!(editor.indent > px(80.0)));
        cx.simulate_keystrokes("cmd-left");
        editor.read_with(cx, |editor, _| assert_eq!(editor.indent, Pixels::ZERO));
    }
}
