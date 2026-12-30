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
    MenuAnchor, MenuCommand, Meter, Modal, Mosaic, Murmuration, NavItem, Notice, Notices,
    NumberField, NumberedMark, Palette, Photo, PhotoReveal, PlaceholderCard, Plate, Playback,
    PopupMenu, Preview, ProgressBar, PropertyRow, Reveal, ScrollBar, ScrollMetrics, SearchBox,
    SegmentedControl, Select, SettingRow, Slider, SoundBars, Stage, SuggestField, Switch,
    SwitchState, Tabs, TagChip, TextArea, TextField, ThumbnailRow, Tile, TileSource, TypingDots,
    Weave, WindowFrame,
};

use crate::support::{Node, build, press_key, tree};

type Drawing = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Setup = fn(&mut Window, &mut App) -> Drawing;

pub struct Check {
    pub component: &'static str,
    pub setup: Setup,
    stops: &'static [(&'static str, &'static str)],
}

fn always_visible<E: IntoElement>(drawing: impl Fn() -> E + 'static) -> Drawing {
    Box::new(move |_, _| {
        div()
            .w(px(400.0))
            .max_w_full()
            .child(drawing())
            .into_any_element()
    })
}

fn live<V: Render + 'static>(element: Entity<V>) -> Drawing {
    always_visible(move || element.clone())
}

pub const CHECKS: &[Check] = &[
    Check {
        component: "Button",
        setup: |_, _| always_visible(|| Button::new("b", "Import").on_click(|_, _, _| {})),
        stops: &[("Button", "Import")],
    },
    Check {
        component: "IconButton",
        setup: |_, _| always_visible(|| IconButton::new("b", Icon::Plus, "New folder")),
        stops: &[("Button", "New folder")],
    },
    Check {
        component: "TextField",
        setup: |_, cx| live(cx.new(|cx| TextField::new("Name", cx))),
        stops: &[("TextInput", "Name")],
    },
    Check {
        component: "SuggestField",
        setup: |window, cx| live(cx.new(|cx| SuggestField::<u32>::new("Subject", window, cx))),
        stops: &[("EditableComboBox", "Subject")],
    },
    Check {
        component: "NumberField",
        setup: |window, cx| live(cx.new(|cx| NumberField::new("Columns", 4, 1..=9, window, cx))),
        stops: &[("NumberInput", "Columns")],
    },
    Check {
        component: "NumberedMark",
        setup: |_, _| {
            always_visible(|| NumberedMark::new("mark", 2, "Open wing").on_click(|_, _, _| {}))
        },
        stops: &[("Button", "2, Open wing")],
    },
    Check {
        component: "TextArea",
        setup: |_, cx| live(cx.new(|cx| TextArea::new("Notes", cx))),
        stops: &[("MultilineTextInput", "Notes")],
    },
    Check {
        component: "Slider",
        setup: |_, _| {
            always_visible(|| Slider::new("d", "Columns", 3.0, 1.0..=9.0).on_change(|_, _, _| {}))
        },
        stops: &[("Slider", "Columns")],
    },
    Check {
        component: "Meter",
        setup: |_, _| always_visible(|| Meter::new("m", "Rating", 3).on_change(|_, _, _| {})),
        stops: &[("Slider", "Rating")],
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
            ("Button", "Copy #BDBDBD"),
            ("Button", "Copy #FFFFFF"),
            ("Button", "Copy #131313"),
        ],
    },
    Check {
        component: "ThumbnailRow",
        setup: |_, cx| live(cx.new(|cx| ThumbnailRow::new(Arc::new(ThreeTiles), 1, cx))),
        stops: &[],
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
                    .child(PlaceholderCard::new("c", 80.0).describe("Searching"))
                    .child(ScrollBar::new("b", scroll).on_scroll(|_, _, _| {}))
            })
        },
        stops: &[],
    },
    Check {
        component: "SearchBox",
        setup: |_, cx| live(cx.new(|cx| SearchBox::new("Search the library", cx))),
        stops: &[("SearchInput", "Search"), ("Button", "Smart search")],
    },
    Check {
        component: "PopupMenu and MenuAnchor",
        setup: |_, cx| {
            let menu =
                cx.new(|cx| PopupMenu::new("Actions", [MenuCommand::new("Open").into()], cx));
            always_visible(move || {
                let trigger = IconButton::new("m", Icon::Options, "More actions")
                    .on_click(PopupMenu::toggler(&menu));
                MenuAnchor::new(trigger, &menu)
            })
        },
        stops: &[("Button", "More actions")],
    },
    Check {
        component: "Select",
        setup: |_, cx| live(cx.new(|cx| Select::new("Sort", ["Name", "Date"], cx))),
        stops: &[("ComboBox", "Sort")],
    },
    Check {
        component: "SegmentedControl",
        setup: |_, _| {
            always_visible(|| {
                SegmentedControl::new("s", "View", 1)
                    .option_with_icon(Icon::Mosaic, "Mosaic")
                    .option_with_icon(Icon::List, "List")
                    .on_choose(|_, _, _| {})
            })
        },
        stops: &[("RadioButton", "List")],
    },
    Check {
        component: "Tabs",
        setup: |_, _| {
            always_visible(|| {
                Tabs::new("a", "Sections", 0)
                    .tab("General")
                    .tab("Notes")
                    .on_choose(|_, _, _| {})
            })
        },
        stops: &[("Tab", "General")],
    },
    Check {
        component: "Switch",
        setup: |_, _| {
            always_visible(|| Switch::new("i", "Sound", SwitchState::On).on_toggle(|_, _, _| {}))
        },
        stops: &[("Switch", "Sound")],
    },
    Check {
        component: "SettingRow",
        setup: |_, _| {
            always_visible(|| {
                SettingRow::new("l", "Sound", SwitchState::On).on_toggle(|_, _, _| {})
            })
        },
        stops: &[("Switch", "Sound")],
    },
    Check {
        component: "Checkbox",
        setup: |_, _| {
            always_visible(|| {
                Checkbox::new("m", "All", CheckState::Partial).on_toggle(|_, _, _| {})
            })
        },
        stops: &[("CheckBox", "All")],
    },
    Check {
        component: "TagChip",
        setup: |_, _| {
            always_visible(|| {
                TagChip::new("e", "blue")
                    .on_click(|_, _, _| {})
                    .on_remove(|_, _| {})
            })
        },
        stops: &[("Button", "blue"), ("Button", "Remove blue")],
    },
    Check {
        component: "NavItem",
        setup: |_, _| {
            always_visible(|| {
                NavItem::new("n", Icon::Folder, "Photos")
                    .count("12")
                    .on_click(|_, _, _| {})
                    .on_receive(|_, _, _| {})
            })
        },
        stops: &[("Button", "Photos")],
    },
    Check {
        component: "Breadcrumbs",
        setup: |_, _| {
            always_visible(|| Breadcrumbs::new("t", "August").ancestor("Photos", |_, _| {}))
        },
        stops: &[("Link", "Photos")],
    },
    Check {
        component: "PropertyRow",
        setup: |_, _| always_visible(|| PropertyRow::new("p", "Format", "PNG")),
        stops: &[("Button", "Copy Format")],
    },
    Check {
        component: "ItemCard",
        setup: |_, _| {
            always_visible(|| {
                ItemCard::new("c", "toucan", "PNG", div().h(px(80.0)))
                    .on_open(|_, _| {})
                    .on_choose(|_, _, _| {})
            })
        },
        stops: &[("ListItem", "toucan, PNG")],
    },
    Check {
        component: "Mosaic",
        setup: |_, cx| {
            let mosaic = cx.new(|cx| Mosaic::new(Arc::new(ThreeTiles), cx));
            Box::new(move |_, _| {
                div()
                    .size(px(400.0))
                    .max_w_full()
                    .child(mosaic.clone())
                    .into_any_element()
            })
        },
        stops: &[("ListBox", "Items")],
    },
    Check {
        component: "ImageViewer",
        setup: |_, cx| {
            let viewer = cx.new(|cx| {
                let mut viewer = ImageViewer::new(cx);
                let photo = Photo::new("toucan", neutral::N300, Bounds::default(), 0.75);
                viewer.show(photo, || None, cx);
                viewer
            });
            Box::new(move |_, _| {
                div()
                    .size(px(400.0))
                    .max_w_full()
                    .child(viewer.clone())
                    .into_any_element()
            })
        },
        stops: &[("Image", "toucan")],
    },
    Check {
        component: "Notices",
        setup: |window, cx| {
            let notices = cx.new(Notices::new);
            notices.update(cx, |notices, cx| {
                let notice = Notice::new("Item deleted").offer("Undo", |_, _| {});
                notices.show(notice, window, cx);
            });
            live(notices)
        },
        stops: &[("Button", "Undo")],
    },
    Check {
        component: "Dialog",
        setup: |window, cx| {
            let dialog =
                cx.new(|cx| Dialog::new("Delete?", "This cannot be undone.", "Delete", cx));
            dialog.update(cx, |dialog, cx| dialog.open(window, cx));
            live(dialog)
        },
        stops: &[("Button", "Cancel"), ("Button", "Delete")],
    },
    Check {
        component: "Modal",
        setup: |window, cx| {
            let field = cx.new(|cx| TextField::new("Search", cx));
            let modal = cx.new(|cx| Modal::new("Choose images", px(320.0), field, cx));
            modal.update(cx, |modal, cx| modal.open(window, cx));
            live(modal)
        },
        stops: &[("TextInput", "Search")],
    },
    Check {
        component: "DropArea and EmptyState",
        setup: |_, _| {
            always_visible(|| {
                DropArea::new("a", "Drop files")
                    .on_drop(|_, _, _| {})
                    .child(
                        EmptyState::new(Icon::Import, "Nothing here yet", "Drop a file.")
                            .action(Button::new("b", "Import")),
                    )
            })
        },
        stops: &[("Button", "Import")],
    },
    Check {
        component: "WindowFrame and Plate",
        setup: |_, _| {
            always_visible(|| {
                let plate = Plate::new("gallery")
                    .in_corner(IconButton::new("c", Icon::Sidebar, "Sidebar"))
                    .action(IconButton::new("new", Icon::Plus, "New window"));
                WindowFrame::new(plate, Button::new("p", "In the panel"))
                    .in_sidebar(NavItem::new("n", Icon::Library, "Library"))
                    .tool(Button::new("f", "In the tools"))
                    .inspector(PropertyRow::new("i", "Format", "PNG"))
            })
        },
        stops: &[
            ("Button", "Sidebar"),
            ("Button", "New window"),
            ("Button", "Library"),
            ("Button", "In the tools"),
            ("Button", "In the panel"),
            ("Button", "Copy Format"),
        ],
    },
    Check {
        component: "AnimatedList",
        setup: |_, _| {
            always_visible(|| {
                AnimatedList::new("f", Axis::Horizontal)
                    .child("a", neutral::N100, Button::new("a", "One"))
                    .child("b", neutral::N100, Button::new("b", "Two"))
            })
        },
        stops: &[("Button", "One"), ("Button", "Two")],
    },
    Check {
        component: "Branch, Weave and Brood",
        setup: |_, _| {
            always_visible(|| {
                div()
                    .child(Branch::new("r", Fold::Open).child(Button::new("a", "Child")))
                    .child(Branch::new("s", Fold::Closed).child(Button::new("b", "Hidden")))
                    .child(Weave::new("t", Button::new("c", "In the block")))
                    .child(Brood::new("n", 2).child(Button::new("d", "Variation")))
            })
        },
        stops: &[
            ("Button", "Child"),
            ("Button", "In the block"),
            ("Button", "Variation"),
        ],
    },
    Check {
        component: "Preview",
        setup: |window, cx| {
            let preview = cx.new(Preview::new);
            preview.update(cx, |preview, cx| {
                let photo = Photo::new("toucan", neutral::N300, Bounds::default(), 0.75);
                preview.open(photo, window, cx);
            });
            live(preview)
        },
        stops: &[("Dialog", "toucan")],
    },
    Check {
        component: "Stage and Backdrop",
        setup: |window, cx| {
            let field = cx.new(|cx| TextField::new("Name", cx));
            let stage = cx.new(|cx| Stage::new(field, window, cx));
            Box::new(move |_, _| {
                div()
                    .size(px(300.0))
                    .child(Backdrop::new(|theme| theme.background.panel))
                    .child(stage.clone())
                    .into_any_element()
            })
        },
        stops: &[("TextInput", "Name")],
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
                    .child(Reveal::new("a", div(), "keep what you find"))
                    .child(LoadingArc::new("b", bands))
                    .child(SoundBars::new(
                        "c",
                        "Toucan call",
                        Playback::Playing,
                        [0.2, 0.8],
                    ))
                    .child(Connector::new("f", exit, arrival))
                    .child(Murmuration::new(
                        "m",
                        LoadState::Loading,
                        "Step 9 of 12",
                        div(),
                    ))
                    .child(TypingDots::new("t", "Thinking", colors))
            })
        },
        stops: &[],
    },
    Check {
        component: "Label, GroupTitle, ProgressBar, Divider, FloatingSurface, PhotoReveal",
        setup: |_, _| {
            always_visible(|| {
                div()
                    .child(Label::new("A phrase", rookery_tokens::text::BODY_MEDIUM))
                    .child(GroupTitle::new("Folders"))
                    .child(ProgressBar::new("p", "Importing", 0.4))
                    .child(Divider)
                    .child(FloatingSurface::new())
                    .child(PhotoReveal::new(
                        "c",
                        neutral::N300,
                        LoadState::Loading,
                        div(),
                    ))
                    .child(TagChip::new("e", "blue"))
                    .child(Button::new("d", "Export").disabled("Nothing selected"))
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
    assert_eq!(found, check.stops, "Tab stops in {}", check.component);
    for node in tree(cx).nodes() {
        assert!(
            !node.is_interactive() || (!node.name().is_empty() && node.role() != "Unknown"),
            "{}: {node:?} takes an action without saying its role and name",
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
    "Contrast",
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
    "LiveCard",
    "LoadState",
    "MenuCommand",
    "MenuEntry",
    "ModalClosed",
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
    "TextSize",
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
        .expect("lib.rs separates the actions from the components");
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
    assert!(
        unaudited.is_empty(),
        "missing from the audit: {unaudited:?}"
    );
}
