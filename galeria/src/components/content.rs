use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};
use rookery_tokens::{Color, text};
use rookery_ui::{
    Button, ColorSwatch, Divider, DropArea, EmptyState, Icon, IconButton, ItemCard, Label, Palette,
    PlaceholderCard, ProgressBar, PropertyRow, ScrollBar, ScrollMetrics, State, TagChip, ThemeExt,
};

use super::{com_largura, grupo, linha};
use crate::motions::photos::Foto;

const ALTURA_DA_FOTO: f32 = 120.0;
const ALTURA_DA_AREA: f32 = 280.0;

const GRALHA_AZUL: usize = 0;
const TUIUIU: usize = 1;

#[derive(IntoElement)]
struct Frases;

impl RenderOnce for Frases {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.theme();
        let frase = "Uma foto da gralha-azul no alto da araucária, de manhã";
        div()
            .flex()
            .flex_col()
            .child(Label::new("Título", text::TITLE_MEDIUM))
            .child(
                Label::new(frase, text::BODY_MEDIUM)
                    .id("cortada")
                    .truncated(),
            )
            .child(
                Label::new(frase, text::BODY_MEDIUM)
                    .id("no-meio")
                    .color(tema.text.medium)
                    .truncated_middle(),
            )
            .child(Divider)
            .child(Label::new("Rótulo", text::LABEL_SMALL).color(tema.text.weak))
    }
}

pub(super) fn itens() -> impl IntoElement {
    grupo(vec![
        linha("Texto e divisor", vec![com_largura(Frases)]),
        linha("Etiqueta", etiquetas()),
        linha("Propriedade", vec![com_largura(propriedades())]),
        linha("Cor e paleta", cores()),
        linha("Cartão de item", cartoes()),
    ])
}

pub(super) fn esperas_e_vazio() -> impl IntoElement {
    grupo(vec![
        linha("Progresso", progressos()),
        linha("Cartão em espera", esperas()),
        linha("Barra de rolagem", vec![rolagem()]),
        linha("Área de soltar", vec![area()]),
    ])
}

fn etiquetas() -> Vec<AnyElement> {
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

fn propriedades() -> impl IntoElement {
    div()
        .child(PropertyRow::new("medidas", "Medidas", "4032 × 3024"))
        .child(PropertyRow::new("tamanho", "Tamanho", "3,2 MB"))
        .child(PropertyRow::new(
            "origem",
            "Origem",
            "gralha-azul-no-alto-da-araucaria.heic",
        ))
}

fn cores() -> Vec<AnyElement> {
    let paleta = [0x3A5F8A, 0x9CC4E4, 0xB08A3C, 0xE8C9A8, 0x4F7A4A, 0x101010].map(Color::hex);
    vec![
        ColorSwatch::new("azul", paleta[0]).into_any_element(),
        ColorSwatch::new("preta", paleta[5]).into_any_element(),
        com_largura(Palette::new("paleta", paleta)),
    ]
}

fn esperas() -> Vec<AnyElement> {
    vec![
        com_largura(PlaceholderCard::new("um", ALTURA_DA_FOTO).describe("Procurando")),
        com_largura(PlaceholderCard::new("dois", ALTURA_DA_FOTO)),
    ]
}

fn rolagem() -> AnyElement {
    let rolagem = ScrollMetrics {
        position: 40.0,
        visible: f64::from(ALTURA_DA_FOTO),
        total: 3.0 * f64::from(ALTURA_DA_FOTO),
    };
    let lugar = div()
        .relative()
        .h(px(ALTURA_DA_FOTO))
        .child(Foto::nova(GRALHA_AZUL, ALTURA_DA_FOTO))
        .child(ScrollBar::new("barra", rolagem));
    com_largura(lugar)
}

fn progressos() -> Vec<AnyElement> {
    [0.0, 0.33, 0.66, 1.0]
        .into_iter()
        .enumerate()
        .map(|(indice, fracao)| {
            let nome = SharedString::from(format!("Exemplo {indice}"));
            ProgressBar::new(("progresso", indice), nome, fracao).into_any_element()
        })
        .collect()
}

fn cartoes() -> Vec<AnyElement> {
    let acoes = |cartao: ItemCard| {
        cartao
            .action(IconButton::new("favorito", Icon::Star, "Favorito"))
            .action(IconButton::new("mais", Icon::Options, "Mais ações"))
    };
    vec![
        com_largura(acoes(ItemCard::new(
            "comum",
            "gralha-azul",
            "JPG",
            Foto::nova(GRALHA_AZUL, ALTURA_DA_FOTO),
        ))),
        com_largura(acoes(
            ItemCard::new(
                "escolhido",
                "tuiuiú no Pantanal",
                "MP4",
                Foto::nova(TUIUIU, ALTURA_DA_FOTO),
            )
            .badge("0:42")
            .state(State::Active),
        )),
    ]
}

fn area() -> AnyElement {
    div()
        .w_full()
        .h(px(ALTURA_DA_AREA))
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
