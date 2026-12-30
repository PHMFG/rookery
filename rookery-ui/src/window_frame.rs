mod focus_trail;

use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, deferred, div, px,
};
use rookery_tokens::{curve, duration, height, radius, space, stroke};

use crate::appearance::{ThemeExt, to_hsla};
use crate::backdrop::Backdrop;
use crate::glyph_flight::{PlateGlyph, PlateName};
use crate::keyboard::Close;
use crate::layer::Layer;
use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::playback::Slide;
use crate::popup_menu::scrim;
use crate::scale::{UiScale, scaled};
use crate::scroll_bar::{ScrollBar, scroll_handle};
use crate::size;

use focus_trail::FocusTrail;

const INSPECTOR_WIDTH: f32 = 1120.0;
const SIDEBAR_WIDTH: f32 = 800.0;
const COMPACT_WIDTH: f32 = 560.0;
const WINDOW_BUTTONS_WIDTH: f32 = 68.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Breakpoint {
    Compact,
    Narrow,
    Medium,
    Wide,
}

impl Breakpoint {
    pub fn of(window: &Window) -> Self {
        Self::from_width(UiScale::of(window).points(window.viewport_size().width))
    }

    fn from_width(width: f32) -> Self {
        if width >= INSPECTOR_WIDTH {
            Self::Wide
        } else if width >= SIDEBAR_WIDTH {
            Self::Medium
        } else if width >= COMPACT_WIDTH {
            Self::Narrow
        } else {
            Self::Compact
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    Nothing,
    Sidebar,
    Inspector,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnState {
    #[default]
    Open,
    Collapsed,
}

impl ColumnState {
    pub fn toggled(self) -> Self {
        match self {
            Self::Open => Self::Collapsed,
            Self::Collapsed => Self::Open,
        }
    }

    fn end(self) -> f32 {
        match self {
            Self::Open => 1.0,
            Self::Collapsed => 0.0,
        }
    }
}

#[derive(IntoElement)]
pub struct Plate {
    name: SharedString,
    corner: Option<AnyElement>,
    actions: Vec<AnyElement>,
}

impl Plate {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            corner: None,
            actions: Vec::new(),
        }
    }

    pub fn in_corner(mut self, button: impl IntoElement) -> Self {
        self.corner = Some(button.into_any_element());
        self
    }

    pub fn action(mut self, button: impl IntoElement) -> Self {
        self.actions.push(button.into_any_element());
        self
    }
}

impl RenderOnce for Plate {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let breakpoint = Breakpoint::of(window);
        let signature = div()
            .flex()
            .min_w_0()
            .items_center()
            .h(scaled(height::CONTROL))
            .gap(scaled(space::S8))
            .child(PlateGlyph::new(theme.on_accent))
            .child(PlateName::new("plate-name".into(), self.name.clone()));
        let plate = div()
            .id("plate")
            .role(Role::Banner)
            .aria_label(self.name)
            .flex()
            .flex_none()
            .w_full()
            .justify_between()
            .relative()
            .child(
                Backdrop::new(|theme| theme.accent)
                    .radius(radius::PANEL)
                    .on_plate(),
            )
            .on_mouse_down(MouseButton::Left, drag_window);
        let actions = div()
            .flex()
            .flex_none()
            .gap(scaled(space::S2))
            .children(self.actions);
        match breakpoint {
            Breakpoint::Compact => plate
                .items_center()
                .h(scaled(size::STRIP_HEIGHT))
                .pl(px(WINDOW_BUTTONS_WIDTH))
                .pr(scaled(space::S8))
                .child(signature)
                .child(actions.children(self.corner)),
            Breakpoint::Narrow | Breakpoint::Medium | Breakpoint::Wide => plate
                .items_end()
                .h(scaled(size::PLATE_HEIGHT))
                .p(scaled(space::S12))
                .children(self.corner.map(in_top_corner))
                .child(signature)
                .child(actions),
        }
    }
}

fn in_top_corner(button: AnyElement) -> Div {
    div()
        .absolute()
        .top(scaled(space::S4))
        .right(scaled(space::S4))
        .child(button)
}

fn drag_window(event: &MouseDownEvent, window: &mut Window, _cx: &mut App) {
    if window.default_prevented() {
        return;
    }
    window.prevent_default();
    if event.click_count == 2 {
        window.titlebar_double_click();
    } else {
        window.start_window_move();
    }
}

type OnCollapse = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct WindowFrame {
    plate: Plate,
    sidebar_panel: Vec<AnyElement>,
    tools: Vec<AnyElement>,
    panel: AnyElement,
    inspector: Option<AnyElement>,
    overlay: Overlay,
    sidebar: ColumnState,
    details: ColumnState,
    on_collapse: Option<OnCollapse>,
}

impl WindowFrame {
    pub fn new(plate: Plate, panel: impl IntoElement) -> Self {
        Self {
            plate,
            sidebar_panel: Vec::new(),
            tools: Vec::new(),
            panel: panel.into_any_element(),
            inspector: None,
            overlay: Overlay::Nothing,
            sidebar: ColumnState::Open,
            details: ColumnState::Open,
            on_collapse: None,
        }
    }

    pub fn in_sidebar(mut self, item: impl IntoElement) -> Self {
        self.sidebar_panel.push(item.into_any_element());
        self
    }

    pub fn tool(mut self, tool: impl IntoElement) -> Self {
        self.tools.push(tool.into_any_element());
        self
    }

    pub fn inspector(mut self, inspector: impl IntoElement) -> Self {
        self.inspector = Some(inspector.into_any_element());
        self
    }

    pub fn overlay(mut self, overlay: Overlay) -> Self {
        self.overlay = overlay;
        self
    }

    pub fn sidebar_column(mut self, column: ColumnState) -> Self {
        self.sidebar = column;
        self
    }

    pub fn inspector_column(mut self, column: ColumnState) -> Self {
        self.details = column;
        self
    }

    pub fn on_collapse(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_collapse = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for WindowFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let breakpoint = Breakpoint::of(window);
        let sidebar = (breakpoint >= Breakpoint::Medium)
            .then(|| Wing::of("side", self.sidebar, size::SIDEBAR_WIDTH, window, cx));
        let details = (breakpoint == Breakpoint::Wide && self.inspector.is_some())
            .then(|| Wing::of("details", self.details, size::INSPECTOR, window, cx));
        let scale = UiScale::of(window);
        let margin = scale.draw(space::S8);
        let tools_inset = match breakpoint {
            Breakpoint::Narrow => px(WINDOW_BUTTONS_WIDTH),
            Breakpoint::Compact => margin,
            Breakpoint::Medium | Breakpoint::Wide => {
                let closed = sidebar.map_or(0.0, |wing| 1.0 - wing.openness.clamp(0.0, 1.0));
                margin + (px(WINDOW_BUTTONS_WIDTH) - margin) * closed
            }
        };
        let panel = panel(self.tools, self.panel, tools_inset, window, cx);
        let inspector = self.inspector.map(|content| {
            let scroll = scroll_handle("inspector-scroll".into(), window, cx);
            inspector(content, &scroll, cx)
        });
        let (at_top, at_side) = match breakpoint {
            Breakpoint::Compact => (Some(self.plate), None),
            Breakpoint::Narrow | Breakpoint::Medium | Breakpoint::Wide => (None, Some(self.plate)),
        };
        let scroll = scroll_handle("sidebar-scroll".into(), window, cx);
        let sidebar_panel = sidebar_panel(at_side, self.sidebar_panel, &scroll);
        let (fixed_sidebar, floating_sidebar) = if breakpoint >= Breakpoint::Medium {
            (sidebar.and_then(|wing| wing.wrap(sidebar_panel, 0.0)), None)
        } else {
            let shown = (self.overlay == Overlay::Sidebar).then(|| {
                sidebar_panel
                    .p(scaled(space::S8))
                    .bg(to_hsla(cx.theme().chrome.background))
            });
            (None, shown)
        };
        let (pinned_inspector, floating_inspector) = if breakpoint == Breakpoint::Wide {
            let wrapped = inspector
                .zip(details)
                .and_then(|(inspector, wing)| wing.wrap(inspector, space::S8));
            (wrapped, None)
        } else {
            (
                None,
                inspector.filter(|_| self.overlay == Overlay::Inspector),
            )
        };
        let shown = match (&floating_sidebar, &floating_inspector) {
            (Some(_), _) => Overlay::Sidebar,
            (None, Some(_)) => Overlay::Inspector,
            (None, None) => Overlay::Nothing,
        };
        let focus = FocusTrail::follow(shown, window, cx);
        let floating = [
            floating_sidebar.map(|sidebar_panel| sidebar_panel.left_0()),
            floating_inspector.map(|inspector| inspector.right_0()),
        ]
        .into_iter()
        .flatten()
        .map(|column| {
            overlay(
                column
                    .track_focus(&focus)
                    .on_mouse_down(MouseButton::Left, drag_window),
                scale,
            )
        });
        let close = self
            .on_collapse
            .filter(|_| self.overlay != Overlay::Nothing && breakpoint != Breakpoint::Wide);
        let middle =
            div()
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .ml(scaled(sidebar.map_or(0.0, Wing::overlap)))
                .mr(scaled(details.map_or(0.0, Wing::overlap)))
                .child(panel)
                .children(close.clone().map(|collapse| {
                    scrim(Layer::Collapsed, move |window, cx| collapse(window, cx))
                }))
                .children(floating);
        div()
            .id("window-frame")
            .size_full()
            .relative()
            .flex()
            .p(scaled(space::S8))
            .child(Backdrop::new(|theme| theme.chrome.background))
            .on_mouse_down(MouseButton::Left, drag_window)
            .when(breakpoint == Breakpoint::Compact, |frame| {
                frame.flex_col().gap(scaled(space::S8))
            })
            .when_some(close, |frame, collapse| {
                frame.on_action(move |_: &Close, window, cx| collapse(window, cx))
            })
            .children(at_top)
            .children(fixed_sidebar)
            .child(middle)
            .children(pinned_inspector)
    }
}

fn region(id: &'static str, role: Role, name: &'static str) -> Stateful<Div> {
    div().id(id).role(role).aria_label(name).flex().flex_col()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Beat {
    from: f32,
    slide: Slide,
}

struct Collapse {
    column: ColumnState,
    beat: Option<Beat>,
}

impl Collapse {
    fn openness(&self, now: Instant) -> f32 {
        let end = self.column.end();
        self.beat.map_or(end, |beat| {
            let progress = beat.slide.progress(curve::SPRING_SHORT, now);
            beat.from + (end - beat.from) * progress
        })
    }

    fn change(&mut self, column: ColumnState, now: Instant, still: bool) {
        if column != self.column {
            let from = self.openness(now);
            self.beat = (!still).then_some(Beat {
                from,
                slide: Slide::new(duration::RESPONSE, now),
            });
            self.column = column;
        }
        self.beat = self.beat.filter(|beat| !beat.slide.finished(now));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Wing {
    openness: f32,
    width: f32,
}

impl Wing {
    fn of(
        id: &'static str,
        column: ColumnState,
        width: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let collapse = window.use_keyed_state(id, cx, |_, _| Collapse { column, beat: None });
        let (now, still) = (now(cx), still(cx));
        let (openness, moving) = collapse.update(cx, |collapse, _| {
            collapse.change(column, now, still);
            (collapse.openness(now), collapse.beat.is_some())
        });
        if moving {
            on_next_frame(window);
        }
        Self { openness, width }
    }

    fn footprint(self) -> f32 {
        self.openness * (self.width + space::S8)
    }

    fn overlap(self) -> f32 {
        self.footprint().min(0.0)
    }

    fn wrap(self, column: Stateful<Div>, indent: f32) -> Option<Div> {
        (self.openness != 0.0).then(|| {
            div()
                .flex_none()
                .h_full()
                .w(scaled(self.footprint().max(0.0)))
                .child(column.h_full().ml(scaled(indent)).w(scaled(self.width)))
        })
    }
}

fn sidebar_panel(
    plate: Option<Plate>,
    items: Vec<AnyElement>,
    scroll: &ScrollHandle,
) -> Stateful<Div> {
    region("sidebar", Role::Navigation, "Sidebar")
        .flex_none()
        .rounded(scaled(radius::PANEL))
        .children(plate)
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("items")
                        .track_scroll(scroll)
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .w(scaled(size::SIDEBAR_WIDTH))
                        .max_w_full()
                        .gap(scaled(space::S2))
                        .py(scaled(space::S8))
                        .overflow_y_scroll()
                        .children(items),
                )
                .child(ScrollBar::from_handle("scroll", scroll)),
        )
}

fn panel_outline(cx: &App) -> Option<Div> {
    cx.theme().border.panel.map(|color| {
        div()
            .absolute()
            .inset_0()
            .rounded(scaled(radius::PANEL))
            .border(scaled(stroke::THIN))
            .border_color(to_hsla(color))
    })
}

fn panel(
    tools: Vec<AnyElement>,
    content: AnyElement,
    indent: Pixels,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let tools = region("tools", Role::Toolbar, "Tools")
        .flex_none()
        .flex_row()
        .items_center()
        .gap(scaled(space::S8))
        .h(scaled(size::STRIP_HEIGHT))
        .pl(indent)
        .pr(scaled(space::S8))
        .when(size::is_cramped(window), |tools| {
            tools
                .h_auto()
                .min_h(scaled(size::STRIP_HEIGHT))
                .py(scaled(space::S8))
                .flex_wrap()
        })
        .on_mouse_down(MouseButton::Left, drag_window)
        .children(tools);
    region("panel", Role::Main, "Content")
        .occlude()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .relative()
        .child(Backdrop::new(|theme| theme.background.panel).radius(radius::PANEL))
        .children(panel_outline(cx))
        .child(tools)
        .child(div().relative().flex_1().min_h_0().child(content))
}

fn inspector(content: AnyElement, scroll: &ScrollHandle, cx: &App) -> Stateful<Div> {
    region("inspector", Role::Complementary, "Inspector")
        .flex_none()
        .w(scaled(size::INSPECTOR))
        .p(scaled(space::S16))
        .relative()
        .child(Backdrop::new(|theme| theme.background.panel).radius(radius::PANEL))
        .children(panel_outline(cx))
        .child(
            div()
                .id("details")
                .track_scroll(scroll)
                .relative()
                .size_full()
                .overflow_y_scroll()
                .child(content),
        )
        .child(ScrollBar::from_handle("scroll", scroll))
}

fn overlay(column: Stateful<Div>, scale: UiScale) -> impl IntoElement {
    deferred(
        column
            .absolute()
            .top_0()
            .bottom_0()
            .max_w_full()
            .occlude()
            .shadow(size::float_shadows(scale)),
    )
    .with_priority(Layer::Collapsed as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_border_overshoots_a_little_and_comes_back() {
        let start = Instant::now();
        let mut sidebar = Collapse {
            column: ColumnState::Open,
            beat: None,
        };
        sidebar.change(ColumnState::Collapsed, start, false);
        let at = |ms| {
            let openness = sidebar.openness(start + std::time::Duration::from_millis(ms));
            Wing {
                openness,
                width: size::SIDEBAR_WIDTH,
            }
            .footprint()
        };
        assert_eq!((at(0), at(333)), (192.0, 0.0));
        let smallest = (0..=33).map(|step| at(step * 10)).fold(0.0, f32::min);
        assert!(smallest < -1.0 && smallest > -space::S8, "{smallest}");
    }

    #[test]
    fn each_width_range_has_its_breakpoint() {
        let boundary_widths =
            [344.0, 559.0, 560.0, 799.0, 800.0, 1119.0, 1120.0, 1440.0].map(Breakpoint::from_width);
        assert_eq!(
            boundary_widths,
            [
                Breakpoint::Compact,
                Breakpoint::Compact,
                Breakpoint::Narrow,
                Breakpoint::Narrow,
                Breakpoint::Medium,
                Breakpoint::Medium,
                Breakpoint::Wide,
                Breakpoint::Wide,
            ]
        );
    }
}
