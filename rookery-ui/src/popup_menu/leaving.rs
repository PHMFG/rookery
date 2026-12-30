use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Div, IntoElement, ParentElement, Pixels, ScrollHandle, Styled, Window,
    canvas, div, px,
};
use rookery_tokens::{Color, radius, space};

use super::{MenuEntry, PopupMenu, highlight_color, row_slot};
use crate::appearance::ThemeExt;
use crate::control::State;
use crate::divider::{divider_slot, title_slot};
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clip::Clip;
use crate::motion::clock::now;
use crate::motion::entrance::fade_in;
use crate::motion::painting::paint_plain;
use crate::scale::scaled;
use crate::size;
use crate::unfold::{Dissolve, Sheet, Unfold};

#[derive(Clone, Default)]
pub(super) struct ScreenPlace {
    area: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub scroll: ScrollHandle,
}

impl ScreenPlace {
    pub fn mark(&self) -> impl IntoElement {
        let area_cell = Rc::clone(&self.area);
        canvas(
            move |area, _, _| area_cell.set(Some(area)),
            |_, (), _, _| {},
        )
        .absolute()
        .inset(scaled(-rookery_tokens::stroke::THIN))
    }
}

pub(super) struct List {
    pub entries: Rc<[MenuEntry]>,
    pub highlight: Option<usize>,
    pub unfold: Unfold,
    pub place: ScreenPlace,
}

struct LeavingSheet {
    dissolve: Dissolve,
    entries: Rc<[MenuEntry]>,
    highlight: Option<usize>,
    arrivals: Vec<f32>,
    scrolled: Pixels,
}

pub(super) struct Exit {
    sheets: Vec<LeavingSheet>,
}

impl List {
    fn leave(self, dissolve: Dissolve, now: Instant) -> LeavingSheet {
        LeavingSheet {
            dissolve,
            arrivals: (0..self.entries.len())
                .map(|index| self.unfold.row_arrival(index, now))
                .collect(),
            entries: self.entries,
            highlight: self.highlight,
            scrolled: self.place.scroll.offset().y,
        }
    }
}

impl Exit {
    pub fn new(first: List, submenu: Option<List>, window: &Window, cx: &mut App) -> Option<Self> {
        let now = now(cx);
        let dissolve = first
            .unfold
            .start_dissolve(first.place.area.get()?, window, cx)?;
        let submenu = submenu.and_then(|list| Some((list.place.area.get()?, list)));
        let sheets = match submenu {
            None => vec![first.leave(dissolve, now)],
            Some((area, submenu)) => {
                let (dissolve, submenu_part) = dissolve.with_other(area);
                vec![first.leave(dissolve, now), submenu.leave(submenu_part, now)]
            }
        };
        Some(Self { sheets })
    }

    pub fn finished(&self, now: Instant) -> bool {
        self.sheets.iter().all(|sheet| sheet.dissolve.finished(now))
    }

    pub fn draw(&self, cx: &App) -> Vec<AnyElement> {
        self.sheets
            .iter()
            .map(|sheet| {
                let position = Placement::Point(sheet.dissolve.area.origin);
                suspend(sheet.draw(cx), position, Layer::PopupMenu).into_any_element()
            })
            .collect()
    }
}

impl LeavingSheet {
    fn draw(&self, cx: &App) -> Div {
        let clip = self.dissolve.clip(now(cx));
        let rows =
            self.entries
                .iter()
                .zip(&self.arrivals)
                .enumerate()
                .map(|(index, (entry, arrival))| {
                    let highlight = State::from(self.highlight == Some(index));
                    leaving_row(entry, highlight, *arrival, &clip, cx)
                });
        self.dissolve
            .close(Sheet::floating(radius::FLOATING, cx), &clip, cx)
            .flex()
            .flex_col()
            .p(scaled(space::S4))
            .child(
                div().flex().flex_col().min_h_0().overflow_hidden().child(
                    div()
                        .relative()
                        .top(self.scrolled)
                        .flex()
                        .flex_none()
                        .flex_col()
                        .children(rows),
                ),
            )
    }
}

fn leaving_row(entry: &MenuEntry, highlight: State, arrival: f32, clip: &Clip, cx: &App) -> Div {
    let theme = cx.theme();
    match entry {
        MenuEntry::Divider if arrival > 0.0 => {
            divider_slot().child(solid_color(theme.border.subtle, 0.0, clip))
        }
        MenuEntry::Divider => divider_slot(),
        MenuEntry::Group(name) => fade_in(
            div().child(title_slot(theme.text.weak).child(clip.at(name.clone()))),
            arrival,
        ),
        MenuEntry::Command(item) => row_slot(cx)
            .when(!item.availability.is_enabled(), |row| {
                row.opacity(size::DISABLED_OPACITY)
            })
            .children(
                (highlight == State::Active)
                    .then(|| solid_color(highlight_color(cx), radius::CONTROL, clip)),
            )
            .child(fade_in(
                PopupMenu::content(item, highlight, clip, cx),
                arrival,
            )),
    }
}

fn solid_color(color: Color, radius: f32, clip: &Clip) -> impl IntoElement {
    let clip = clip.clone();
    canvas(
        |_, _, _| (),
        move |area, (), window, _| {
            clip.paint(area, window, |window| {
                paint_plain(area, radius, color, window)
            });
        },
    )
    .absolute()
    .inset(px(0.0))
}
