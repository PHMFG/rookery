mod leaving;

use std::mem;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Point, Render, RenderOnce, Role,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
};
use rookery_tokens::{Color, height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::{Availability, State, disable};
use crate::divider::{Divider, GroupTitle};
use crate::icon::Icon;
use crate::keyboard::{Close, Direction, neighbor};
use crate::layer::{Layer, Placement, suspend};
use crate::motion::background::{Background, Tones};
use crate::motion::clip::Clip;
use crate::motion::clock::now;
use crate::motion::entrance::{Delayed, fade_in};
use crate::scale::{UiScale, scaled};
use crate::scroll_bar::{ScrollBar, scroll_handle};
use crate::size;
use crate::unfold::{Unfold, surface};

use leaving::{Exit, List, ScreenPlace};

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Intent {
    #[default]
    Normal,
    Destructive,
}

#[derive(Clone)]
enum Effect {
    Nothing,
    Act(Callback),
    OpenRequest(Rc<[MenuEntry]>),
}

#[derive(Clone)]
pub struct MenuCommand {
    label: SharedString,
    icon: Option<Icon>,
    shortcut: Option<SharedString>,
    intent: Intent,
    checked: Option<State>,
    availability: Availability,
    effect: Effect,
}

#[derive(Clone)]
pub enum MenuEntry {
    Command(MenuCommand),
    Group(SharedString),
    Divider,
}

impl From<MenuCommand> for MenuEntry {
    fn from(item: MenuCommand) -> Self {
        Self::Command(item)
    }
}

impl MenuEntry {
    fn item(&self) -> Option<&MenuCommand> {
        match self {
            Self::Command(item) if item.availability.is_enabled() => Some(item),
            Self::Command(_) | Self::Group(_) | Self::Divider => None,
        }
    }
}

impl MenuCommand {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            intent: Intent::Normal,
            checked: None,
            availability: Availability::Enabled,
            effect: Effect::Nothing,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }

    pub fn checked(mut self, state: State) -> Self {
        self.checked = Some(state);
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_choose(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.effect = Effect::Act(Rc::new(action));
        self
    }

    pub fn submenu(mut self, entries: impl IntoIterator<Item = MenuEntry>) -> Self {
        self.effect = Effect::OpenRequest(entries.into_iter().collect());
        self
    }

    fn children(&self) -> Option<&Rc<[MenuEntry]>> {
        match &self.effect {
            Effect::OpenRequest(entries) => Some(entries),
            Effect::Nothing | Effect::Act(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    First,
    Submenu,
}

#[derive(Default)]
struct Submenu {
    highlight: Option<usize>,
    place: ScreenPlace,
}

struct Row {
    level: Level,
    index: usize,
    highlight: State,
    progress: f32,
}

struct OpenState {
    position: Placement,
    highlight: Option<usize>,
    submenu: Option<Submenu>,
    before: Option<FocusHandle>,
    unfold: Unfold,
    place: ScreenPlace,
}

#[derive(Default)]
enum Phase {
    #[default]
    Closed,
    Open(OpenState),
    Leaving(Exit),
}

impl Phase {
    fn open_state(&self) -> Option<&OpenState> {
        match self {
            Self::Open(open) => Some(open),
            Self::Closed | Self::Leaving(_) => None,
        }
    }

    fn open_state_mut(&mut self) -> Option<&mut OpenState> {
        match self {
            Self::Open(open) => Some(open),
            Self::Closed | Self::Leaving(_) => None,
        }
    }
}

pub struct PopupMenu {
    name: SharedString,
    entries: Rc<[MenuEntry]>,
    focus: FocusHandle,
    submenu_focus: FocusHandle,
    phase: Phase,
}

impl Focusable for PopupMenu {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PopupMenu {
    pub fn new(
        name: impl Into<SharedString>,
        entries: impl IntoIterator<Item = MenuEntry>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            name: name.into(),
            entries: entries.into_iter().collect(),
            focus: cx.focus_handle(),
            submenu_focus: cx.focus_handle(),
            phase: Phase::Closed,
        }
    }

    pub fn set_entries(
        &mut self,
        entries: impl IntoIterator<Item = MenuEntry>,
        cx: &mut Context<Self>,
    ) {
        self.replace_entries(entries);
        cx.notify();
    }

    pub(crate) fn replace_entries(&mut self, entries: impl IntoIterator<Item = MenuEntry>) {
        self.entries = entries.into_iter().collect();
    }

    pub fn is_open(&self) -> bool {
        self.phase.open_state().is_some()
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_placed(Placement::Below, window, cx);
    }

    pub fn open_at(&mut self, point: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_placed(Placement::Point(point), window, cx);
    }

    fn open_placed(&mut self, position: Placement, window: &mut Window, cx: &mut Context<Self>) {
        let before = match mem::take(&mut self.phase) {
            Phase::Open(open) => open.before,
            Phase::Closed | Phase::Leaving(_) => window.focused(cx),
        };
        self.phase = Phase::Open(OpenState {
            position,
            highlight: None,
            submenu: None,
            before,
            unfold: Unfold::from_pointer(window, cx),
            place: ScreenPlace::default(),
        });
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open() {
            return;
        }
        let children = self.submenu_entries().cloned();
        let Phase::Open(open) = mem::take(&mut self.phase) else {
            return;
        };
        let submenu = open.submenu.zip(children).map(|(submenu, entries)| List {
            entries,
            highlight: submenu.highlight,
            unfold: Unfold::ready(),
            place: submenu.place,
        });
        let first = List {
            entries: Rc::clone(&self.entries),
            highlight: open.highlight,
            unfold: open.unfold,
            place: open.place,
        };
        self.phase = Exit::new(first, submenu, window, cx).map_or(Phase::Closed, Phase::Leaving);
        match open.before {
            Some(before) => before.focus(window, cx),
            None => window.blur(cx),
        }
        cx.notify();
    }

    pub fn toggler(menu: &Entity<Self>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let menu = menu.clone();
        move |click, window, cx| {
            menu.update(cx, |menu, cx| {
                if menu.is_open() {
                    menu.close(window, cx);
                } else {
                    menu.open(window, cx);
                    if click.is_keyboard() {
                        menu.walk(Direction::Next, cx);
                    }
                }
            });
        }
    }

    fn select(&mut self, level: Level, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.set_highlight(level, index, cx);
        let Some(item) = self.highlighted_item() else {
            return;
        };
        match item.effect.clone() {
            Effect::OpenRequest(_) => self.enter_submenu(window, cx),
            Effect::Act(action) => {
                self.close(window, cx);
                window.defer(cx, move |window, cx| action(window, cx));
            }
            Effect::Nothing => self.close(window, cx),
        }
    }

    fn set_highlight(&mut self, level: Level, index: usize, cx: &mut Context<Self>) {
        let entries = Rc::clone(&self.entries);
        let Some(open) = self.phase.open_state_mut() else {
            return;
        };
        match level {
            Level::First if open.highlight == Some(index) && open.submenu.is_some() => {}
            Level::First => {
                open.highlight = Some(index);
                open.submenu = entries
                    .get(index)
                    .and_then(MenuEntry::item)
                    .and_then(MenuCommand::children)
                    .map(|_| Submenu::default());
            }
            Level::Submenu => {
                open.submenu.get_or_insert_default().highlight = Some(index);
            }
        }
        cx.notify();
    }

    fn submenu_entries(&self) -> Option<&Rc<[MenuEntry]>> {
        let highlight = self.phase.open_state()?.highlight?;
        self.entries.get(highlight)?.item()?.children()
    }

    fn highlighted_item(&self) -> Option<&MenuCommand> {
        let open = self.phase.open_state()?;
        match open.submenu.as_ref().and_then(|menu| menu.highlight) {
            Some(index) => self.submenu_entries()?.get(index)?.item(),
            None => self.entries.get(open.highlight?)?.item(),
        }
    }

    fn walk(&mut self, direction: Direction, cx: &mut Context<Self>) {
        let first_entries = Rc::clone(&self.entries);
        let children = self.submenu_entries().cloned();
        let Some(open) = self.phase.open_state_mut() else {
            return;
        };
        let next = |entries: &[MenuEntry], current| {
            neighbor(current, direction, entries.len(), |index| {
                entries[index].item().is_some()
            })
        };
        match (&mut open.submenu, children) {
            (Some(submenu), Some(children)) if submenu.highlight.is_some() => {
                submenu.highlight = next(&children, submenu.highlight);
            }
            _ => {
                open.highlight = next(&first_entries, open.highlight);
                open.submenu = None;
            }
        }
        cx.notify();
    }

    fn go_to_end(&mut self, direction: Direction, cx: &mut Context<Self>) {
        if let Some(open) = self.phase.open_state_mut() {
            match &mut open.submenu {
                Some(submenu) if submenu.highlight.is_some() => return,
                _ => open.highlight = None,
            }
        }
        self.walk(direction, cx);
    }

    fn enter_submenu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(children) = self.submenu_entries().cloned() else {
            return;
        };
        if let Some(open) = self.phase.open_state_mut() {
            open.submenu.get_or_insert_default().highlight =
                neighbor(None, Direction::Next, children.len(), |index| {
                    children[index].item().is_some()
                });
            self.submenu_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn leave_submenu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(open) = self.phase.open_state_mut() else {
            return false;
        };
        let was_inside = open
            .submenu
            .take()
            .is_some_and(|submenu| submenu.highlight.is_some());
        if was_inside {
            self.focus.focus(window, cx);
            cx.notify();
        }
        was_inside
    }

    fn on_close(&mut self, _: &Close, window: &mut Window, cx: &mut Context<Self>) {
        if !self.leave_submenu(window, cx) {
            self.close(window, cx);
        }
    }

    fn press_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.modified() {
            return;
        }
        match keys.key.as_str() {
            "down" => self.walk(Direction::Next, cx),
            "up" => self.walk(Direction::Previous, cx),
            "home" => self.go_to_end(Direction::Next, cx),
            "end" => self.go_to_end(Direction::Previous, cx),
            "right" => self.enter_submenu(window, cx),
            "left" => {
                self.leave_submenu(window, cx);
            }
            "enter" | "space" => {
                if let Some((level, index)) = self.highlight_position() {
                    self.select(level, index, window, cx);
                }
            }
            letter => self.go_to_letter(letter, cx),
        }
        cx.stop_propagation();
    }

    fn highlight_position(&self) -> Option<(Level, usize)> {
        let open = self.phase.open_state()?;
        match open.submenu.as_ref().and_then(|menu| menu.highlight) {
            Some(index) => Some((Level::Submenu, index)),
            None => Some((Level::First, open.highlight?)),
        }
    }

    fn go_to_letter(&mut self, letter: &str, cx: &mut Context<Self>) {
        let first_entries = Rc::clone(&self.entries);
        let Some(open) = self.phase.open_state_mut() else {
            return;
        };
        if open
            .submenu
            .as_ref()
            .is_some_and(|menu| menu.highlight.is_some())
        {
            return;
        }
        let found = neighbor(
            open.highlight,
            Direction::Next,
            first_entries.len(),
            |index| {
                first_entries[index]
                    .item()
                    .is_some_and(|item| starts_with(&item.label, letter))
            },
        );
        if found.is_some() {
            open.highlight = found;
            open.submenu = None;
            cx.notify();
        }
    }

    fn list(
        &self,
        level: Level,
        name: SharedString,
        entries: &[MenuEntry],
        highlight: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focus = match level {
            Level::First => &self.focus,
            Level::Submenu => &self.submenu_focus,
        };
        let (narrowest, widest) = size::floating_widths(window);
        let limit = window.viewport_size().height - UiScale::of(window).draw(2.0 * space::S8);
        let unfold = match level {
            Level::First => self.unfold(),
            Level::Submenu => Unfold::ready(),
        };
        let place = self.place(level).unwrap_or_default();
        unfold.follow(entries.len(), window, cx);
        let now = now(cx);
        let shown_entries: Vec<AnyElement> = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let progress = unfold.row_arrival(index, now);
                match entry {
                    MenuEntry::Divider => Delayed::new(Divider, progress > 0.0).into_any_element(),
                    MenuEntry::Group(name) => {
                        fade_in(div().child(GroupTitle::new(name.clone())), progress)
                            .into_any_element()
                    }
                    MenuEntry::Command(item) => {
                        let highlight = State::from(highlight == Some(index));
                        let row = Row {
                            level,
                            index,
                            highlight,
                            progress,
                        };
                        self.row(row, item, window, cx).into_any_element()
                    }
                }
            })
            .collect();
        surface(unfold, window, cx)
            .id(match level {
                Level::First => "menu",
                Level::Submenu => "submenu",
            })
            .role(Role::Menu)
            .aria_label(name)
            .track_focus(focus)
            .min_w(scaled(narrowest))
            .max_w(scaled(widest))
            .max_h(limit)
            .on_key_down(cx.listener(Self::press_key))
            .on_action(cx.listener(Self::on_close))
            .child(place.mark())
            .child(Scrollable::new("items", shown_entries).with_handle(&place.scroll))
    }

    fn place(&self, level: Level) -> Option<ScreenPlace> {
        let open = self.phase.open_state()?;
        match level {
            Level::First => Some(open.place.clone()),
            Level::Submenu => Some(open.submenu.as_ref()?.place.clone()),
        }
    }

    fn unfold(&self) -> Unfold {
        self.phase
            .open_state()
            .map_or(Unfold::ready(), |open| open.unfold)
    }

    fn row(
        &self,
        row: Row,
        item: &MenuCommand,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Row {
            level,
            index,
            highlight,
            progress,
        } = row;
        let submenu = match (level, highlight) {
            (Level::First, State::Active) => self.open_submenu(window, cx),
            _ => None,
        };
        let row = list_row(
            ("item", index),
            Role::MenuItem,
            item.label.clone(),
            highlight,
            cx,
        )
        .when_some(item.shortcut.clone(), |row, shortcut| {
            row.aria_keyshortcuts(shortcut)
        })
        .when_some(item.checked, |row, checked| {
            row.aria_toggled(match checked {
                State::Active => Toggled::True,
                State::Normal => Toggled::False,
            })
        })
        .when(item.children().is_some(), |row| {
            row.aria_expanded(submenu.is_some())
        })
        .child(fade_in(
            Self::content(item, highlight, &Clip::whole(), cx),
            progress,
        ))
        .children(submenu);
        match &item.availability {
            Availability::Disabled(reason) => disable(row, reason.clone()),
            Availability::Enabled => row
                .on_mouse_move(cx.listener(move |menu, _, _, cx| {
                    menu.set_highlight(level, index, cx);
                }))
                .on_click(cx.listener(move |menu, _, window, cx| {
                    menu.select(level, index, window, cx);
                })),
        }
    }

    fn open_submenu(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let highlight = self.phase.open_state()?.submenu.as_ref()?.highlight;
        let parent = self
            .entries
            .get(self.phase.open_state()?.highlight?)?
            .item()?;
        let children = Rc::clone(parent.children()?);
        let list = self.list(
            Level::Submenu,
            parent.label.clone(),
            &children,
            highlight,
            window,
            cx,
        );
        Some(suspend(list, Placement::Beside, Layer::PopupMenu).into_any_element())
    }

    fn content(item: &MenuCommand, highlight: State, clip: &Clip, cx: &App) -> Div {
        let theme = cx.theme();
        let color = match item.intent {
            Intent::Normal => theme.text.strong,
            Intent::Destructive => theme.signal.error,
        };
        let shortcut_color = match highlight {
            State::Active => theme.text.medium,
            State::Normal => theme.text.weak,
        };
        let icon = match item.checked {
            Some(State::Active) => Some(Icon::Check),
            Some(State::Normal) | None => item.icon,
        };
        let reserves_space = item.checked.is_some() && icon.is_none();
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(scaled(space::S4))
            .children(icon.map(|icon| clip.at(icon.draw(color))))
            .when(reserves_space, |row| {
                row.child(div().flex_none().size(scaled(height::ICON)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(to_hsla(color))
                    .child(clip.at(item.label.clone())),
            )
            .children(item.shortcut.clone().map(|shortcut| {
                with_style(div(), text::LABEL_SMALL)
                    .flex_none()
                    .pl(scaled(space::S12))
                    .text_color(to_hsla(shortcut_color))
                    .child(clip.at(shortcut))
            }))
            .when(item.children().is_some(), |row| {
                row.child(clip.at(Icon::Right.draw(shortcut_color)))
            })
    }
}

#[derive(IntoElement)]
pub(crate) struct Scrollable {
    id: &'static str,
    rows: Vec<AnyElement>,
    handle: Option<ScrollHandle>,
    silent: bool,
}

impl Scrollable {
    pub fn new(id: &'static str, rows: Vec<AnyElement>) -> Self {
        Self {
            id,
            rows,
            handle: None,
            silent: false,
        }
    }

    pub fn with_handle(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }
}

impl RenderOnce for Scrollable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = self
            .handle
            .unwrap_or_else(|| scroll_handle(self.id.into(), window, cx));
        let bar = ScrollBar::from_handle("scroll", &handle);
        div()
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .id(self.id)
                    .track_scroll(&handle)
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.rows),
            )
            .child(if self.silent { bar.silent() } else { bar })
    }
}

pub(crate) fn starts_with(label: &str, letter: &str) -> bool {
    letter.chars().count() == 1 && label.to_lowercase().starts_with(&letter.to_lowercase())
}

fn row_slot(cx: &App) -> Div {
    with_style(div(), text::BODY_MEDIUM)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(scaled(height::CONTROL))
        .pl(scaled(space::S4))
        .pr(scaled(space::S8))
        .text_color(to_hsla(cx.theme().text.strong))
}

fn highlight_color(cx: &App) -> Color {
    cx.theme().background.control_hover
}

pub(crate) fn silent_row(
    id: impl Into<gpui::ElementId>,
    highlight: State,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let background = Background::new(
        "background".into(),
        radius::CONTROL,
        Tones {
            rest: None,
            hover: Some(highlight_color(cx)),
            peck: Some(theme.background.control),
        },
    );
    row_slot(cx)
        .id(id)
        .child(background.lit(highlight == State::Active))
}

pub(crate) fn list_row(
    id: impl Into<gpui::ElementId>,
    role: Role,
    name: SharedString,
    highlight: State,
    cx: &App,
) -> Stateful<Div> {
    silent_row(id, highlight, cx)
        .role(role)
        .aria_label(name)
        .when(highlight == State::Active, |row| {
            row.aria_active_descendant()
        })
}

pub(crate) fn scrim(
    layer: Layer,
    on_press: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_press = Rc::new(on_press);
    let scrim = [MouseButton::Left, MouseButton::Right].into_iter().fold(
        div().size_full().occlude(),
        |scrim, button| {
            let on_press = Rc::clone(&on_press);
            scrim.on_mouse_down(button, move |_, window, cx| {
                window.prevent_default();
                on_press(window, cx);
            })
        },
    );
    suspend(scrim, Placement::WholeWindow, layer)
}

impl Render for PopupMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().absolute().inset_0();
        if matches!(&self.phase, Phase::Leaving(exit) if exit.finished(now(cx))) {
            self.phase = Phase::Closed;
        }
        let open = match &self.phase {
            Phase::Closed => return root.invisible(),
            Phase::Leaving(exit) => return root.children(exit.draw(cx)),
            Phase::Open(open) => open,
        };
        let entries = Rc::clone(&self.entries);
        let list = self.list(
            Level::First,
            self.name.clone(),
            &entries,
            open.highlight,
            window,
            cx,
        );
        let menu = cx.entity();
        root.child(scrim(Layer::PopupMenu, move |window, cx| {
            menu.update(cx, |menu, cx| menu.close(window, cx));
        }))
        .child(suspend(list, open.position, Layer::PopupMenu))
    }
}

#[derive(IntoElement)]
pub struct MenuAnchor {
    trigger: AnyElement,
    menu: Entity<PopupMenu>,
}

impl MenuAnchor {
    pub fn new(trigger: impl IntoElement, menu: &Entity<PopupMenu>) -> Self {
        Self {
            trigger: trigger.into_any_element(),
            menu: menu.clone(),
        }
    }
}

impl RenderOnce for MenuAnchor {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .relative()
            .flex_none()
            .child(self.trigger)
            .child(self.menu)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use rookery_tokens::{Brand, ColorMode};

    use super::*;

    #[gpui::test]
    fn highlight_is_visible_and_the_text_is_legible_in_both_modes(cx: &mut TestAppContext) {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            cx.update(|cx| {
                crate::init(cx, Brand::NEUTRAL, mode).expect("the fonts come with the package");
                let (theme, tone) = (cx.theme(), highlight_color(cx));
                assert!(tone.contrast(theme.background.floating) > 1.25);
                for text in [theme.text.strong, theme.text.medium, theme.signal.error] {
                    assert!(text.contrast(tone) >= 4.5);
                }
            });
        }
    }
}
