use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div,
};
use rookery_tokens::{Color, text};
use rookery_ui::{
    Button, ColorSwatch, Divider, DropArea, EmptyState, Icon, IconButton, ItemCard, Label, Palette,
    PlaceholderCard, ProgressBar, PropertyRow, ScrollBar, ScrollMetrics, State, TagChip, ThemeExt,
    ThumbnailRow, scaled,
};

use super::{group, row, with_width};
use crate::motions::photos::Photo;

const PHOTO_HEIGHT: f32 = 120.0;
const DROP_AREA_HEIGHT: f32 = 280.0;
const EMPTY_STATE_WIDTH: f32 = 240.0;

const AZURE_JAY: usize = 0;
const JABIRU: usize = 1;

#[derive(IntoElement)]
struct Phrases;

impl RenderOnce for Phrases {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let phrase = "A photo of an azure jay high up in an araucaria, in the morning";
        div()
            .flex()
            .flex_col()
            .child(Label::new("Title", text::TITLE_MEDIUM))
            .child(
                Label::new(phrase, text::BODY_MEDIUM)
                    .id("end-cut")
                    .truncated(),
            )
            .child(
                Label::new(phrase, text::BODY_MEDIUM)
                    .id("middle-cut")
                    .color(theme.text.medium)
                    .truncated_middle(),
            )
            .child(Divider)
            .child(Label::new("Label", text::LABEL_SMALL).color(theme.text.weak))
    }
}

pub(super) fn items(thumbnails: Entity<ThumbnailRow>) -> impl IntoElement {
    let thumbnails = div().w_full().child(thumbnails).into_any_element();
    group(vec![
        row("Text and divider", vec![with_width(Phrases)]),
        row("Tag", tags()),
        row("Property", vec![with_width(properties())]),
        row("Color and palette", colors()),
        row("Item card", cards()),
        row("Thumbnail row", vec![thumbnails]),
    ])
}

pub(super) fn waiting_and_empty() -> impl IntoElement {
    group(vec![
        row("Progress", progress_bars()),
        row("Placeholder card", placeholders()),
        row("Scroll bar", vec![scroll_bar()]),
        row("Drop area", vec![area()]),
        row("Empty state", vec![empty_state()]),
    ])
}

fn tags() -> Vec<AnyElement> {
    vec![
        TagChip::new("static", "JPG").into_any_element(),
        TagChip::new("filter", "blue")
            .on_click(|_, _, _| {})
            .into_any_element(),
        TagChip::new("on", "birds")
            .state(State::Active)
            .on_click(|_, _, _| {})
            .into_any_element(),
        TagChip::new("removable", "Pantanal")
            .on_remove(|_, _| {})
            .into_any_element(),
    ]
}

fn properties() -> impl IntoElement {
    div()
        .child(PropertyRow::new("dimensions", "Dimensions", "4032 × 3024"))
        .child(PropertyRow::new("size", "Size", "3.2 MB"))
        .child(PropertyRow::new(
            "source",
            "Source",
            "azure-jay-high-up-in-an-araucaria.heic",
        ))
}

fn colors() -> Vec<AnyElement> {
    let palette = [0x3A5F8A, 0x9CC4E4, 0xB08A3C, 0xE8C9A8, 0x4F7A4A, 0x101010].map(Color::hex);
    vec![
        ColorSwatch::new("blue", palette[0]).into_any_element(),
        ColorSwatch::new("black", palette[5]).into_any_element(),
        with_width(Palette::new("palette", palette)),
    ]
}

fn placeholders() -> Vec<AnyElement> {
    vec![
        with_width(PlaceholderCard::new("one", PHOTO_HEIGHT).describe("Searching")),
        with_width(PlaceholderCard::new("two", PHOTO_HEIGHT)),
    ]
}

fn scroll_bar() -> AnyElement {
    let metrics = ScrollMetrics {
        position: 40.0,
        visible: f64::from(PHOTO_HEIGHT),
        total: 3.0 * f64::from(PHOTO_HEIGHT),
    };
    let place = div()
        .relative()
        .h(scaled(PHOTO_HEIGHT))
        .child(Photo::new(AZURE_JAY, PHOTO_HEIGHT))
        .child(ScrollBar::new("bar", metrics));
    with_width(place)
}

fn progress_bars() -> Vec<AnyElement> {
    [0.0, 0.33, 0.66, 1.0]
        .into_iter()
        .enumerate()
        .map(|(index, fraction)| {
            let name = SharedString::from(format!("Example {index}"));
            ProgressBar::new(("progress", index), name, fraction).into_any_element()
        })
        .collect()
}

fn cards() -> Vec<AnyElement> {
    let actions = |card: ItemCard| {
        card.action(IconButton::new("favorite", Icon::Star, "Favorite"))
            .action(IconButton::new("more", Icon::Options, "More actions"))
    };
    vec![
        with_width(actions(ItemCard::new(
            "plain",
            "azure-jay",
            "JPG",
            Photo::new(AZURE_JAY, PHOTO_HEIGHT),
        ))),
        with_width(actions(
            ItemCard::new(
                "selected",
                "jabiru in the Pantanal",
                "MP4",
                Photo::new(JABIRU, PHOTO_HEIGHT),
            )
            .badge("0:42")
            .state(State::Active),
        )),
    ]
}

fn area() -> AnyElement {
    div()
        .w_full()
        .h(scaled(DROP_AREA_HEIGHT))
        .child(
            DropArea::new("area", "Drop files")
                .on_drop(|_, _, _| {})
                .child(
                    EmptyState::new(
                        Icon::Import,
                        "No files yet",
                        "Drop a file here or choose a folder.",
                    )
                    .action(Button::new("choose", "Choose folder")),
                ),
        )
        .into_any_element()
}

fn empty_state() -> AnyElement {
    div()
        .w(scaled(EMPTY_STATE_WIDTH))
        .max_w_full()
        .child(EmptyState::new(
            Icon::Import,
            "Nothing here yet",
            "Drop files or folders anywhere in the window.",
        ))
        .into_any_element()
}
