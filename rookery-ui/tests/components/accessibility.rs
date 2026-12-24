use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Bounds, Entity, IntoElement, ParentElement, Point, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{
    AnimatedList, Arc as LoadingArc, Axis, Backdrop, Branch, Breadcrumbs, Brood, Button,
    CheckState, Checkbox, ColorSwatch, Connector, Dialog, Divider, DropArea, EmptyState,
    FloatingSurface, Fold, GroupTitle, Icon, IconButton, ImageViewer, ItemCard, Label, LoadState,
    MenuAnchor, MenuCommand, Meter, Mosaic, Murmuration, NavItem, Notice, Notices, NumberField,
    Palette, Photo, PhotoReveal, PlaceholderCard, Plate, Playback, PopupMenu, Preview, ProgressBar,
    PropertyRow, Reveal, ScrollBar, ScrollMetrics, SearchBox, SegmentedControl, Select, SettingRow,
    Slider, SoundBars, Stage, SuggestField, Switch, SwitchState, Tabs, TagChip, TextArea,
    TextField, Tile, TileSource, TypingDots, Weave, WindowFrame,
};

use crate::support::{Node, build, press_key, tree};

type Drawing = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Setup = fn(&mut Window, &mut App) -> Drawing;

struct Check {
    component: &'static str,
    setup: Setup,
    stops: &'static [(&'static str, &'static str)],
}

fn always_visible<E: IntoElement>(drawing: impl Fn() -> E + 'static) -> Drawing {
    Box::new(move |_, _| div().w(px(400.0)).child(drawing()).into_any_element())
}

fn live<V: Render + 'static>(element: Entity<V>) -> Drawing {
    always_visible(move || element.clone())
}

const CHECKS: &[Check] = &[
    Check {
        component: "Button",
        setup: |_, _| always_visible(|| Button::new("b", "Importar").on_click(|_, _, _| {})),
        stops: &[("Button", "Importar")],
    },
    Check {
        component: "IconButton",
        setup: |_, _| always_visible(|| IconButton::new("b", Icon::Plus, "Nova pasta")),
        stops: &[("Button", "Nova pasta")],
    },
    Check {
        component: "TextField",
        setup: |_, cx| live(cx.new(|cx| TextField::new("Nome", cx))),
        stops: &[("TextInput", "Nome")],
    },
    Check {
        component: "SuggestField",
        setup: |window, cx| live(cx.new(|cx| SuggestField::<u32>::new("Assunto", window, cx))),
        stops: &[("EditableComboBox", "Assunto")],
    },
    Check {
        component: "NumberField",
        setup: |window, cx| live(cx.new(|cx| NumberField::new("Colunas", 4, 1..=9, window, cx))),
        stops: &[("NumberInput", "Colunas")],
    },
    Check {
        component: "TextArea",
        setup: |_, cx| live(cx.new(|cx| TextArea::new("Notas", cx))),
        stops: &[("MultilineTextInput", "Notas")],
    },
    Check {
        component: "Slider",
        setup: |_, _| {
            always_visible(|| Slider::new("d", "Colunas", 3.0, 1.0..=9.0).on_change(|_, _, _| {}))
        },
        stops: &[("Slider", "Colunas")],
    },
    Check {
        component: "Meter",
        setup: |_, _| always_visible(|| Meter::new("m", "Nota", 3).on_change(|_, _, _| {})),
        stops: &[("Slider", "Nota")],
    },
    Check {
        component: "ColorSwatch and Palette",
        setup: |_, _| {
            always_visible(|| {
                div()
                    .child(ColorSwatch::new("a", neutral::N300))
                    .child(Palette::new("p", [neutral::N0, neutral::N900]))
            })
        },
        stops: &[
            ("Button", "Copiar #BDBDBD"),
            ("Button", "Copiar #FFFFFF"),
            ("Button", "Copiar #131313"),
        ],
    },
    Check {
        component: "ScrollBar and PlaceholderCard",
        setup: |_, _| {
            always_visible(|| {
                let scroll = ScrollMetrics {
                    position: 0.0,
                    visible: 10.0,
                    total: 99.0,
                };
                div()
                    .relative()
                    .child(PlaceholderCard::new("c", 80.0).describe("Procurando"))
                    .child(ScrollBar::new("b", scroll).on_scroll(|_, _, _| {}))
            })
        },
        stops: &[],
    },
    Check {
        component: "SearchBox",
        setup: |_, cx| live(cx.new(|cx| SearchBox::new("Buscar na biblioteca", cx))),
        stops: &[("SearchInput", "Buscar"), ("Button", "Busca inteligente")],
    },
    Check {
        component: "PopupMenu and MenuAnchor",
        setup: |_, cx| {
            let menu = cx.new(|cx| PopupMenu::new("Ações", [MenuCommand::new("Abrir").into()], cx));
            always_visible(move || {
                let trigger = IconButton::new("m", Icon::Options, "Mais ações")
                    .on_click(PopupMenu::toggler(&menu));
                MenuAnchor::new(trigger, &menu)
            })
        },
        stops: &[("Button", "Mais ações")],
    },
    Check {
        component: "Select",
        setup: |_, cx| live(cx.new(|cx| Select::new("Ordem", ["Nome", "Data"], cx))),
        stops: &[("ComboBox", "Ordem")],
    },
    Check {
        component: "SegmentedControl",
        setup: |_, _| {
            always_visible(|| {
                SegmentedControl::new("s", "Vista", 1)
                    .option_with_icon(Icon::Mosaic, "Mosaico")
                    .option_with_icon(Icon::List, "Lista")
                    .on_choose(|_, _, _| {})
            })
        },
        stops: &[("RadioButton", "Lista")],
    },
    Check {
        component: "Tabs",
        setup: |_, _| {
            always_visible(|| {
                Tabs::new("a", "Partes", 0)
                    .tab("Geral")
                    .tab("Notas")
                    .on_choose(|_, _, _| {})
            })
        },
        stops: &[("Tab", "Geral")],
    },
    Check {
        component: "Switch",
        setup: |_, _| {
            always_visible(|| Switch::new("i", "Som", SwitchState::On).on_toggle(|_, _, _| {}))
        },
        stops: &[("Switch", "Som")],
    },
    Check {
        component: "SettingRow",
        setup: |_, _| {
            always_visible(|| SettingRow::new("l", "Som", SwitchState::On).on_toggle(|_, _, _| {}))
        },
        stops: &[("Switch", "Som")],
    },
    Check {
        component: "Checkbox",
        setup: |_, _| {
            always_visible(|| {
                Checkbox::new("m", "Todos", CheckState::Partial).on_toggle(|_, _, _| {})
            })
        },
        stops: &[("CheckBox", "Todos")],
    },
    Check {
        component: "TagChip",
        setup: |_, _| {
            always_visible(|| {
                TagChip::new("e", "azul")
                    .on_click(|_, _, _| {})
                    .on_remove(|_, _| {})
            })
        },
        stops: &[("Button", "azul"), ("Button", "Tirar azul")],
    },
    Check {
        component: "NavItem",
        setup: |_, _| {
            always_visible(|| {
                NavItem::new("n", Icon::Folder, "Fotos")
                    .count("12")
                    .on_click(|_, _, _| {})
                    .on_receive(|_, _, _| {})
            })
        },
        stops: &[("Button", "Fotos")],
    },
    Check {
        component: "Breadcrumbs",
        setup: |_, _| {
            always_visible(|| Breadcrumbs::new("t", "Agosto").ancestor("Fotos", |_, _| {}))
        },
        stops: &[("Link", "Fotos")],
    },
    Check {
        component: "PropertyRow",
        setup: |_, _| always_visible(|| PropertyRow::new("p", "Formato", "PNG")),
        stops: &[("Button", "Copiar Formato")],
    },
    Check {
        component: "ItemCard",
        setup: |_, _| {
            always_visible(|| {
                ItemCard::new("c", "gralha", "PNG", div().h(px(80.0)))
                    .on_open(|_, _| {})
                    .on_choose(|_, _, _| {})
            })
        },
        stops: &[("ListItem", "gralha, PNG")],
    },
    Check {
        component: "Mosaic",
        setup: |_, cx| {
            let mosaic = cx.new(|cx| Mosaic::new(Arc::new(ThreeTiles), cx));
            Box::new(move |_, _| {
                div()
                    .size(px(400.0))
                    .child(mosaic.clone())
                    .into_any_element()
            })
        },
        stops: &[("ListBoxOption", "Item 1")],
    },
    Check {
        component: "ImageViewer",
        setup: |_, cx| {
            let viewer = cx.new(|cx| {
                let mut viewer = ImageViewer::new(cx);
                let photo = Photo::new("gralha", neutral::N300, Bounds::default(), 0.75);
                viewer.show(photo, || None, cx);
                viewer
            });
            Box::new(move |_, _| {
                div()
                    .size(px(400.0))
                    .child(viewer.clone())
                    .into_any_element()
            })
        },
        stops: &[("Image", "gralha")],
    },
    Check {
        component: "Notices",
        setup: |window, cx| {
            let notices = cx.new(Notices::new);
            notices.update(cx, |notices, cx| {
                let notice = Notice::new("Item apagado").offer("Desfazer", |_, _| {});
                notices.show(notice, window, cx);
            });
            live(notices)
        },
        stops: &[("Button", "Desfazer")],
    },
    Check {
        component: "Dialog",
        setup: |window, cx| {
            let dialog = cx.new(|cx| Dialog::new("Apagar?", "Não volta.", "Apagar", cx));
            dialog.update(cx, |dialog, cx| dialog.open(window, cx));
            live(dialog)
        },
        stops: &[("Button", "Cancelar"), ("Button", "Apagar")],
    },
    Check {
        component: "DropArea and EmptyState",
        setup: |_, _| {
            always_visible(|| {
                DropArea::new("a", "Soltar arquivos")
                    .on_drop(|_, _, _| {})
                    .child(
                        EmptyState::new(Icon::Import, "Nada aqui ainda", "Solte um arquivo.")
                            .action(Button::new("b", "Importar")),
                    )
            })
        },
        stops: &[("Button", "Importar")],
    },
    Check {
        component: "WindowFrame and Plate",
        setup: |_, _| {
            always_visible(|| {
                let plate = Plate::new("galeria")
                    .in_corner(IconButton::new("c", Icon::Sidebar, "Barra lateral"))
                    .action(IconButton::new("nova", Icon::Plus, "Nova janela"));
                WindowFrame::new(plate, Button::new("p", "No painel"))
                    .in_sidebar(NavItem::new("n", Icon::Library, "Biblioteca"))
                    .tool(Button::new("f", "Nas ferramentas"))
                    .inspector(PropertyRow::new("i", "Formato", "PNG"))
            })
        },
        stops: &[
            ("Button", "Barra lateral"),
            ("Button", "Nova janela"),
            ("Button", "Biblioteca"),
            ("Button", "Nas ferramentas"),
            ("Button", "No painel"),
            ("Button", "Copiar Formato"),
        ],
    },
    Check {
        component: "AnimatedList",
        setup: |_, _| {
            always_visible(|| {
                AnimatedList::new("f", Axis::Horizontal)
                    .child("a", neutral::N100, Button::new("a", "Um"))
                    .child("b", neutral::N100, Button::new("b", "Dois"))
            })
        },
        stops: &[("Button", "Um"), ("Button", "Dois")],
    },
    Check {
        component: "Branch, Weave and Brood",
        setup: |_, _| {
            always_visible(|| {
                div()
                    .child(Branch::new("r", Fold::Open).child(Button::new("a", "Filha")))
                    .child(Branch::new("s", Fold::Closed).child(Button::new("b", "Escondida")))
                    .child(Weave::new("t", Button::new("c", "No bloco")))
                    .child(Brood::new("n", 2).child(Button::new("d", "Variação")))
            })
        },
        stops: &[
            ("Button", "Filha"),
            ("Button", "No bloco"),
            ("Button", "Variação"),
        ],
    },
    Check {
        component: "Preview",
        setup: |window, cx| {
            let preview = cx.new(Preview::new);
            preview.update(cx, |preview, cx| {
                let photo = Photo::new("gralha", neutral::N300, Bounds::default(), 0.75);
                preview.open(photo, window, cx);
            });
            live(preview)
        },
        stops: &[("Dialog", "gralha")],
    },
    Check {
        component: "Stage and Backdrop",
        setup: |window, cx| {
            let field = cx.new(|cx| TextField::new("Nome", cx));
            let stage = cx.new(|cx| Stage::new(field, window, cx));
            Box::new(move |_, _| {
                div()
                    .size(px(300.0))
                    .child(Backdrop::new(|theme| theme.background.panel))
                    .child(stage.clone())
                    .into_any_element()
            })
        },
        stops: &[("TextInput", "Nome")],
    },
    Check {
        component: "Reveal, Arc, SoundBars, Connector, Murmuration and TypingDots",
        setup: |_, _| {
            always_visible(|| {
                let colors = [neutral::N300, neutral::N500, neutral::N700];
                let bands = [neutral::N100, neutral::N300, neutral::N500, neutral::N700];
                let (exit, arrival) = (Point::default(), point(px(80.0), px(40.0)));
                div()
                    .relative()
                    .child(Reveal::new("a", div(), "guarde o que achar"))
                    .child(LoadingArc::new("b", bands))
                    .child(SoundBars::new(
                        "c",
                        "Som da gralha",
                        Playback::Playing,
                        [0.2, 0.8],
                    ))
                    .child(Connector::new("f", exit, arrival))
                    .child(Murmuration::new(
                        "m",
                        LoadState::Loading,
                        "Passo 9 de 12",
                        div(),
                    ))
                    .child(TypingDots::new("t", "Pensando", colors))
            })
        },
        stops: &[],
    },
    Check {
        component: "Label, GroupTitle, ProgressBar, Divider, FloatingSurface, PhotoReveal",
        setup: |_, _| {
            always_visible(|| {
                div()
                    .child(Label::new("Uma frase", rookery_tokens::text::BODY_MEDIUM))
                    .child(GroupTitle::new("Pastas"))
                    .child(ProgressBar::new("p", "Importando", 0.4))
                    .child(Divider)
                    .child(FloatingSurface::new())
                    .child(PhotoReveal::new(
                        "c",
                        neutral::N300,
                        LoadState::Loading,
                        div(),
                    ))
                    .child(TagChip::new("e", "azul"))
                    .child(Button::new("d", "Exportar").disabled("Nada escolhido"))
            })
        },
        stops: &[],
    },
];

struct ThreeTiles;

impl TileSource for ThreeTiles {
    fn total(&self) -> usize {
        3
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }
}

fn tab_stops(cx: &mut VisualTestContext) -> Vec<Node> {
    let mut focuses = Vec::new();
    let mut stops = Vec::new();
    loop {
        press_key(cx, "tab");
        let Some(focus) = cx.update(|window, cx| window.focused(cx)) else {
            return stops;
        };
        if focuses.contains(&focus) {
            return stops;
        }
        focuses.push(focus);
        stops.push(tree(cx).focused());
    }
}

fn check_component(check: &Check, cx: &mut TestAppContext) {
    let setup = check.setup;
    let cx = build(cx, |window, cx| setup(window, cx));
    let stops = tab_stops(cx);
    let found: Vec<(&str, &str)> = stops
        .iter()
        .map(|node| (node.role(), node.name()))
        .collect();
    assert_eq!(found, check.stops, "paradas do Tab em {}", check.component);
    for node in tree(cx).nodes() {
        assert!(
            !node.is_interactive() || (!node.name().is_empty() && node.role() != "Unknown"),
            "{}: {node:?} aceita ação sem dizer papel e nome",
            check.component
        );
    }
}

#[test]
fn every_interactive_component_has_a_role_a_name_and_a_keyboard_stop() {
    for check in CHECKS {
        let mut cx = TestAppContext::single();
        check_component(check, &mut cx);
        cx.quit();
    }
}

const NOT_COMPONENTS: &[&str] = &[
    "Appearance",
    "Attached",
    "Axis",
    "Breakpoint",
    "ButtonSize",
    "Captions",
    "CheckState",
    "Chosen",
    "ColumnState",
    "DialogAnswer",
    "DraggedItems",
    "Emphasis",
    "Fold",
    "Glyph",
    "Host",
    "Icon",
    "ImagePoint",
    "Intent",
    "ListColumn",
    "LoadState",
    "MenuCommand",
    "MenuEntry",
    "MosaicEvent",
    "Motion",
    "Notice",
    "NumberChanged",
    "Overlay",
    "Photo",
    "Playback",
    "PreviewClosed",
    "ScrollMetrics",
    "SearchBoxMode",
    "Searched",
    "Selection",
    "Side",
    "SidebarLevel",
    "State",
    "SuggestFieldEvent",
    "Suggestion",
    "SuggestionQuery",
    "SwitchState",
    "TextFieldEvent",
    "ThemeExt",
    "Tile",
    "TileCount",
    "TileLayout",
    "TileRect",
    "TileSource",
    "Tooltip",
    "ViewMode",
    "ViewerEvent",
];

#[test]
fn new_component_must_be_added_to_the_audit() {
    let (public_names, _) = include_str!("../../src/lib.rs")
        .split_once("pub mod actions")
        .expect("lib.rs separa as ações das peças");
    let unaudited: Vec<&str> = public_names
        .lines()
        .skip_while(|row| !row.starts_with("pub use"))
        .flat_map(|row| row.split(|letter: char| !letter.is_alphanumeric()))
        .filter(|name| name.starts_with(char::is_uppercase))
        .filter(|name| !NOT_COMPONENTS.contains(name))
        .filter(|name| {
            let checked_case = |check: &Check| {
                check
                    .component
                    .split([' ', ','])
                    .any(|checked_case| checked_case == *name)
            };
            !CHECKS.iter().any(checked_case)
        })
        .collect();
    assert!(unaudited.is_empty(), "faltam no exame: {unaudited:?}");
}
