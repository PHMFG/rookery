use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};
use rookery_tokens::{Color, text};
use rookery_ui::{
    Button, ColorSwatch, Divider, DropArea, EmptyState, Icon, IconButton, ItemCard, Label, Palette,
    PlaceholderCard, ProgressBar, PropertyRow, ScrollBar, ScrollMetrics, State, TagChip, ThemeExt,
};

use super::{group, row, with_width};
use crate::motions::photos::Photo;

const PHOTO_HEIGHT: f32 = 120.0;
const DROP_AREA_HEIGHT: f32 = 280.0;

const AZURE_JAY: usize = 0;
const JABIRU: usize = 1;

#[derive(IntoElement)]
struct Phrases;

impl RenderOnce for Phrases {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let phrase = "Uma foto da gralha-azul no alto da araucária, de manhã";
        div()
            .flex()
            .flex_col()
            .child(Label::new("Título", text::TITLE_MEDIUM))
            .child(
                Label::new(phrase, text::BODY_MEDIUM)
                    .id("cortada")
                    .truncated(),
            )
            .child(
                Label::new(phrase, text::BODY_MEDIUM)
                    .id("no-meio")
                    .color(theme.text.medium)
                    .truncated_middle(),
            )
            .child(Divider)
            .child(Label::new("Rótulo", text::LABEL_SMALL).color(theme.text.weak))
    }
}

pub(super) fn items() -> impl IntoElement {
    group(vec![
        row("Texto e divisor", vec![with_width(Phrases)]),
        row("Etiqueta", tags()),
        row("Propriedade", vec![with_width(properties())]),
        row("Cor e paleta", colors()),
        row("Cartão de item", cards()),
    ])
}

pub(super) fn waiting_and_empty() -> impl IntoElement {
    group(vec![
        row("Progresso", progress_bars()),
        row("Cartão em espera", placeholders()),
        row("Barra de rolagem", vec![scroll_bar()]),
        row("Área de soltar", vec![area()]),
    ])
}

fn tags() -> Vec<AnyElement> {
    vec![
        TagChip::new("parada", "JPG").into_any_element(),
        TagChip::new("filtro", "azul")
            .on_click(|_, _, _| {})
            .into_any_element(),
        TagChip::new("ligada", "aves")
            .state(State::Active)
            .on_click(|_, _, _| {})
            .into_any_element(),
        TagChip::new("removivel", "Pantanal")
            .on_remove(|_, _| {})
            .into_any_element(),
    ]
}

fn properties() -> impl IntoElement {
    div()
        .child(PropertyRow::new("medidas", "Medidas", "4032 × 3024"))
        .child(PropertyRow::new("tamanho", "Tamanho", "3,2 MB"))
        .child(PropertyRow::new(
            "origem",
            "Origem",
            "gralha-azul-no-alto-da-araucaria.heic",
        ))
}

fn colors() -> Vec<AnyElement> {
    let palette = [0x3A5F8A, 0x9CC4E4, 0xB08A3C, 0xE8C9A8, 0x4F7A4A, 0x101010].map(Color::hex);
    vec![
        ColorSwatch::new("azul", palette[0]).into_any_element(),
        ColorSwatch::new("preta", palette[5]).into_any_element(),
        with_width(Palette::new("paleta", palette)),
    ]
}

fn placeholders() -> Vec<AnyElement> {
    vec![
        with_width(PlaceholderCard::new("um", PHOTO_HEIGHT).describe("Procurando")),
        with_width(PlaceholderCard::new("dois", PHOTO_HEIGHT)),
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
        .h(px(PHOTO_HEIGHT))
        .child(Photo::new(AZURE_JAY, PHOTO_HEIGHT))
        .child(ScrollBar::new("barra", metrics));
    with_width(place)
}

fn progress_bars() -> Vec<AnyElement> {
    [0.0, 0.33, 0.66, 1.0]
        .into_iter()
        .enumerate()
        .map(|(index, fraction)| {
            let name = SharedString::from(format!("Exemplo {index}"));
            ProgressBar::new(("progresso", index), name, fraction).into_any_element()
        })
        .collect()
}

fn cards() -> Vec<AnyElement> {
    let actions = |card: ItemCard| {
        card.action(IconButton::new("favorito", Icon::Star, "Favorito"))
            .action(IconButton::new("mais", Icon::Options, "Mais ações"))
    };
    vec![
        with_width(actions(ItemCard::new(
            "comum",
            "gralha-azul",
            "JPG",
            Photo::new(AZURE_JAY, PHOTO_HEIGHT),
        ))),
        with_width(actions(
            ItemCard::new(
                "escolhido",
                "tuiuiú no Pantanal",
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
        .h(px(DROP_AREA_HEIGHT))
        .child(
            DropArea::new("area", "Soltar arquivos")
                .on_drop(|_, _, _| {})
                .child(
                    EmptyState::new(
                        Icon::Import,
                        "Nenhum arquivo ainda",
                        "Solte um arquivo aqui ou escolha uma pasta.",
                    )
                    .action(Button::new("escolher", "Escolher pasta")),
                ),
        )
        .into_any_element()
}
