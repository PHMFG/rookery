use gpui::{
    AnyElement, App, BorderStyle, Bounds, IntoElement, ParentElement, Pixels, SharedString, Styled,
    Window, div, point, px, quad, size, transparent_black,
};
use rookery_tokens::{Color, height, radius, stroke, text};

use super::arrangement::{Slot, ViewMode};
use super::live::LivePainting;
use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::card_frame::{paint_box, paint_choice};
use crate::control::ring_color;
use crate::motion::entrance::fade_in;
use crate::motion::outline::Departure;
use crate::motion::painting::{Stroke, paint_plain, run_stroke};
use crate::photo_reveal::paint_cover;
use crate::picture::Picture;
use crate::scale::{UiScale, scaled};
use crate::size;
use crate::switch::CheckState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectionMark {
    NoneYet,
    Selected,
}

pub(super) struct ItemPainting {
    pub index: usize,
    pub slot: Slot,
    pub color: Color,
    pub picture: Picture,
    pub mark: SelectionMark,
    pub opening: f32,
    pub landing: f32,
    pub data: Vec<SharedString>,
    pub text: Option<AnyElement>,
    pub badge: Option<AnyElement>,
}

pub(super) struct Wording {
    pub name: SharedString,
    pub beside: Vec<AnyElement>,
    pub gap: f32,
}

pub(super) fn format(describe: String, cx: &App) -> AnyElement {
    with_style(div(), text::LABEL_SMALL)
        .flex_none()
        .text_color(to_hsla(cx.theme().text.weak))
        .child(gpui::Text::new_inaccessible(describe.into()))
        .into_any_element()
}

pub(super) fn write(
    wording: Wording,
    view: ViewMode,
    mark: SelectionMark,
    arrival: f32,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let name_color = match mark {
        SelectionMark::Selected => theme.accent_text,
        SelectionMark::NoneYet => theme.text.strong,
    };
    let style = match view {
        ViewMode::Mosaic | ViewMode::Grid => text::LABEL_SMALL,
        ViewMode::List => text::BODY_MEDIUM,
    };
    let row = with_style(div(), style)
        .size_full()
        .flex()
        .items_center()
        .gap(scaled(wording.gap))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .text_color(to_hsla(name_color))
                .child(gpui::Text::new_inaccessible(wording.name)),
        )
        .children(wording.beside);
    fade_in(row, arrival).into_any_element()
}

pub(super) fn paint_item(
    painting: &ItemPainting,
    live: Option<LivePainting>,
    view: ViewMode,
    window: &mut Window,
    cx: &mut App,
) {
    let Slot {
        photo,
        item,
        radius,
    } = painting.slot;
    let came_alive = live.is_some_and(|mut live| live.paint(photo, radius, window, cx));
    if !came_alive {
        paint_still(painting, window, cx);
    }
    match (view, painting.mark) {
        (_, SelectionMark::NoneYet) => {}
        (ViewMode::Mosaic | ViewMode::Grid, SelectionMark::Selected) => {
            paint_choice(photo, painting.landing, window, cx)
        }
        (ViewMode::List, SelectionMark::Selected) => {
            outline_row(item, painting.landing, window, cx);
            let side = UiScale::of(window).draw(height::CHIP);
            let frame = Bounds::centered_at(photo.center(), size(side, side));
            paint_box(frame, CheckState::Checked, painting.landing, window, cx);
        }
    }
}

fn paint_still(painting: &ItemPainting, window: &mut Window, cx: &App) {
    let Slot { photo, radius, .. } = painting.slot;
    painting
        .picture
        .paint(photo, radius, painting.color, window, cx);
    if painting.opening < 1.0 && painting.picture.arrives() {
        paint_cover(photo, radius, painting.color, painting.opening, window);
    }
}

pub(super) fn underline_row(row: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let thickness = UiScale::of(window).draw(stroke::THIN);
    let underline = Bounds::new(
        point(row.left(), row.bottom() - thickness),
        size(row.size.width, thickness),
    );
    paint_plain(underline, 0.0, cx.theme().border.subtle, window);
}

fn outline_row(row: Bounds<Pixels>, progress: f32, window: &mut Window, cx: &App) {
    let stroke = Stroke {
        radius: radius::CONTROL,
        thickness: size::RING,
        color: ring_color(window, cx),
    };
    run_stroke(row, &stroke, Departure::TopCorner, progress, window);
}

pub(super) fn paint_marquee(frame: Bounds<Pixels>, window: &mut Window, cx: &App) {
    window.paint_quad(quad(
        frame,
        px(0.0),
        transparent_black(),
        UiScale::of(window).draw(size::RING),
        to_hsla(cx.theme().accent_text),
        BorderStyle::Solid,
    ));
}
