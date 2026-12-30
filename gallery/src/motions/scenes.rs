use std::time::Duration;

use gpui::{
    AnyElement, AppContext, Context, IntoElement, ParentElement, Styled, Window, div, point,
};
use rookery_tokens::{Brand, Color, ColorMode, neutral, radius, space, stroke, text};
use rookery_ui::{
    AnimatedList, Arc, Axis, Branch, Brood, Button, ColorSwatch, ColumnState, Connector, DropArea,
    Emphasis, EmptyState, Fold, Glyph, Icon, IconButton, ItemCard, Label, LoadState, MenuAnchor,
    MenuCommand, MenuEntry, Mosaic, MosaicEvent, Murmuration, NavItem, Notice, Notices, Palette,
    PhotoReveal, PlaceholderCard, Plate, Playback, PopupMenu, Preview, ProgressBar, PropertyRow,
    Reveal, SearchBox, SearchBoxMode, Searched, SegmentedControl, Selection, SettingRow,
    SidebarLevel, SoundBars, State, SwitchState, Tabs, TagChip, TextField, ThemeExt, TypingDots,
    ViewMode, Weave, WindowFrame, fly_to, scaled, set_brand, set_color_mode,
};

use super::photos::{Birds, COLORS, FlyingBird, LivingBird, Photo};
use super::{Demo, Scene, Trigger};

const SWEEP: &str = "sweep";
const RADIATE: &str = "radiate";
const OUTLINE: &str = "outline";
const FLY: &str = "fly";
const WALK: &str = "walk";
const REPEAT: &str = "repeat";

const PHOTOS: usize = 18;
const BARS: usize = 28;
const LOADING: Duration = Duration::from_millis(400);
const COLORFUL: Brand = Brand {
    accent_light: rookery_tokens::Accent {
        background: Color::hex(0x3A5F8A),
        hover: Color::hex(0x2C4A6D),
        on_accent: neutral::N0,
    },
    accent_dark: rookery_tokens::Accent {
        background: Color::hex(0x3A5F8A),
        hover: Color::hex(0x2C4A6D),
        on_accent: neutral::N0,
    },
    chrome_light: rookery_tokens::Chrome {
        background: Color::hex(0x3A5F8A),
        hover: Color::hex(0x4E719A),
        outline: Color::hex(0x3A5F8A),
        ..Brand::NEUTRAL.chrome_light
    },
    ..Brand::NEUTRAL
};
const NEW_GLYPH: Glyph = Glyph::new([0b11011, 0b10101, 0b01110, 0b10101, 0b11011]);

type SceneContext<'a> = Context<'a, Demo>;

fn nothing(_: &mut Demo, _: &mut Window, _: &mut SceneContext) {}

fn toggle(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) {
    demo.on = !demo.on;
}

const fn scene(
    name: &'static str,
    family: &'static str,
    trigger: Trigger,
    prepare: super::Prepare,
    draw: super::Draw,
) -> Scene {
    Scene {
        name,
        family,
        trigger,
        prepare,
        draw,
    }
}

pub(crate) const SCENES: &[Scene] = &[
    scene(
        "Sweep",
        SWEEP,
        Trigger::Hand("Move the mouse over it"),
        nothing,
        buttons,
    ),
    scene("Trail", SWEEP, Trigger::Button(toggle), nothing, trail),
    scene("Arrival", SWEEP, Trigger::Button(load), nothing, arrival),
    scene(
        "Sniff",
        SWEEP,
        Trigger::Button(sniff),
        with_search_box,
        sniff_view,
    ),
    scene(
        "Unravel",
        SWEEP,
        Trigger::Button(unravel),
        with_mosaic,
        unravel_view,
    ),
    scene(
        "Measured flight",
        SWEEP,
        Trigger::Button(nothing),
        nothing,
        measured_flight,
    ),
    scene(
        "Nightfall",
        SWEEP,
        Trigger::Button(fall_night),
        nothing,
        nightfall,
    ),
    scene("Wing", SWEEP, Trigger::Button(toggle), nothing, wing),
    scene("Weave", SWEEP, Trigger::Button(nothing), nothing, weave),
    scene("Thread", SWEEP, Trigger::Button(turn_off), nothing, thread),
    scene("Arc", SWEEP, Trigger::Button(nothing), nothing, arc),
    scene("Reveal", SWEEP, Trigger::Button(nothing), nothing, reveal),
    scene("Peck", RADIATE, Trigger::Hand("Click"), nothing, buttons),
    scene(
        "Unfold",
        RADIATE,
        Trigger::Hand("Click the button"),
        with_menu,
        unfold,
    ),
    scene(
        "Sparkle",
        RADIATE,
        Trigger::Button(toggle),
        nothing,
        sparkle,
    ),
    scene(
        "Echo",
        RADIATE,
        Trigger::Hand("Click a color"),
        nothing,
        echo,
    ),
    scene(
        "Landing",
        OUTLINE,
        Trigger::Button(toggle),
        nothing,
        landing,
    ),
    scene(
        "Warning",
        OUTLINE,
        Trigger::Button(warn),
        with_text_field,
        warning,
    ),
    scene("Nest", OUTLINE, Trigger::Hand("Drag a file"), nothing, nest),
    scene(
        "Migration",
        FLY,
        Trigger::Button(fly),
        with_mosaic,
        migration,
    ),
    scene(
        "Glyph flight",
        FLY,
        Trigger::Button(fly_again),
        nothing,
        glyph_flight,
    ),
    scene(
        "Murmuration",
        FLY,
        Trigger::Button(generate),
        generate,
        murmuration,
    ),
    scene("Leap", WALK, Trigger::Button(nothing), nothing, leap),
    scene("Branch", WALK, Trigger::Button(toggle), nothing, branch),
    scene(
        "Formation",
        WALK,
        Trigger::Button(form),
        with_mosaic,
        mosaic,
    ),
    scene(
        "Dive",
        WALK,
        Trigger::Hand("Double-click"),
        with_preview,
        dive,
    ),
    scene(
        "Flock",
        WALK,
        Trigger::Hand("Drag the selected ones"),
        with_selected,
        mosaic,
    ),
    scene("Perch", WALK, Trigger::Button(notify), with_notices, perch),
    scene("Brood", WALK, Trigger::Button(nothing), nothing, brood),
    scene(
        "Breathe",
        REPEAT,
        Trigger::Hand("Never stops"),
        nothing,
        breathe,
    ),
    scene("Song", REPEAT, Trigger::Hand("Never stops"), sing, song),
    scene(
        "Trill",
        REPEAT,
        Trigger::Hand("Never stops"),
        nothing,
        trill,
    ),
];

fn centered(component: impl IntoElement) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .content_center()
        .gap(scaled(space::S12))
        .p(scaled(space::S16))
        .child(component)
        .into_any_element()
}

fn in_column(components: Vec<AnyElement>) -> AnyElement {
    centered(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(scaled(space::S12))
            .w_full()
            .children(components),
    )
}

fn buttons(_: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    in_column(vec![
        Button::new("primary", "Import files")
            .emphasis(Emphasis::Primary)
            .into_any_element(),
        Button::new("secondary", "Export files").into_any_element(),
        IconButton::new("settings", Icon::Sliders, "Settings").into_any_element(),
    ])
}

fn switch_state(on: bool) -> SwitchState {
    if on {
        SwitchState::On
    } else {
        SwitchState::Off
    }
}

fn trail(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    centered(
        SettingRow::new("sound", "Sound on import", switch_state(demo.on))
            .help("Plays when it finishes.")
            .on_toggle(cx.processor(|demo, new, _, cx| {
                demo.on = new == SwitchState::On;
                cx.notify();
            })),
    )
}

fn load(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    demo.load = LoadState::Loading;
    demo.after(LOADING, cx, |demo| {
        demo.load = LoadState::Ready;
    });
}

fn arrival(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let load = demo.load;
    let cards = (0..6).map(|which| {
        div().w(scaled(92.0)).child(
            PhotoReveal::new(
                ("photo", which),
                Photo::color(which),
                load,
                Photo::new(which, 72.0),
            )
            .order(which),
        )
    });
    let grid: Vec<_> = cards.collect();
    centered(
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(scaled(space::S12))
            .children(grid),
    )
}

fn with_mosaic(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    demo.actors.mosaic = Some(cx.new(|cx| {
        let mut mosaic =
            Mosaic::new(Birds::new(0..PHOTOS), cx).with_live_cards(LivingBird::on_card);
        mosaic.set_column_width(120.0, cx);
        mosaic
    }));
}

fn with_search_box(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    with_mosaic(demo, window, cx);
    let search_box = cx.new(|cx| SearchBox::new("Search by meaning", cx));
    cx.subscribe_in(
        &search_box,
        window,
        |demo, _, searched: &Searched, window, cx| {
            if searched.mode == SearchBoxMode::Smart && !searched.text.is_empty() {
                demo.on = false;
                sniff(demo, window, cx);
            }
        },
    )
    .detach();
    demo.actors.search_box = Some(search_box);
}

fn sniff_view(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .p(scaled(space::S12))
                .pb_0()
                .children(demo.actors.search_box.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .children(demo.actors.mosaic.clone()),
        )
        .into_any_element()
}

fn mosaic(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    div()
        .size_full()
        .children(demo.actors.mosaic.clone())
        .into_any_element()
}

fn change_mosaic(
    demo: &Demo,
    cx: &mut SceneContext,
    change: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>),
) {
    if let Some(mosaic) = &demo.actors.mosaic {
        mosaic.update(cx, change);
    }
}

fn sniff(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    demo.on = !demo.on;
    let on = demo.on;
    change_mosaic(demo, cx, |mosaic, cx| {
        if on {
            let matching = Birds::new((0..PHOTOS).filter(|photo| photo % 3 == 0));
            mosaic.highlight_matches(matching, |new| Some(new * 3), cx);
        } else {
            mosaic.set_source(Birds::new(0..PHOTOS), window, cx);
        }
    });
}

fn unravel(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    let removed = demo.round;
    change_mosaic(demo, cx, |mosaic, cx| {
        let remaining = Birds::new((0..PHOTOS + removed).skip(removed));
        mosaic.remove(&Selection::only(0), remaining, cx);
    });
}

fn unravel_view(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let theme = cx.theme();
    let names = ["blue", "birds", "Pantanal", "morning", "nest"];
    let round = demo.round;
    let tags = names
        .into_iter()
        .enumerate()
        .filter(|(index, _)| *index != 1 || round.is_multiple_of(2))
        .fold(
            AnimatedList::new("tags", Axis::Horizontal),
            |list, (_, name)| list.child(name, theme.background.control, TagChip::new(name, name)),
        );
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(div().p(scaled(space::S12)).child(tags))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .children(demo.actors.mosaic.clone()),
        )
        .into_any_element()
}

fn measured_flight(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let steps = [0.1, 0.45, 0.7, 1.0];
    let fraction = steps[demo.round % steps.len()];
    centered(ProgressBar::new("progress", "Importing", fraction))
}

fn fall_night(_: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    let other = match cx.theme().mode {
        ColorMode::Light => ColorMode::Dark,
        ColorMode::Dark => ColorMode::Light,
    };
    set_color_mode(cx, other);
}

fn nightfall(_: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    in_column(vec![
        Label::new(
            "The new color rises up the whole window.",
            text::BODY_MEDIUM,
        )
        .into_any_element(),
        Button::new("button", "Export files").into_any_element(),
        ProgressBar::new("progress", "Example", 0.6).into_any_element(),
    ])
}

fn wing(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let column = if demo.on {
        ColumnState::Collapsed
    } else {
        ColumnState::Open
    };
    let cards = (0..4).map(|which| {
        div()
            .flex_1()
            .rounded(scaled(radius::CONTROL))
            .child(Photo::new(which, 60.0))
    });
    let panel = div()
        .size_full()
        .flex()
        .gap(scaled(space::S8))
        .p(scaled(space::S8))
        .children(cards.take(2));
    WindowFrame::new(Plate::new("gallery"), panel)
        .in_sidebar(NavItem::new("all", Icon::Library, "All").state(State::Active))
        .in_sidebar(NavItem::new("inbox", Icon::Inbox, "Inbox"))
        .sidebar_column(column)
        .into_any_element()
}

fn weave(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let block = div()
        .w(scaled(280.0))
        .p(scaled(space::S16))
        .child(Label::new("A new block on the page.", text::BODY_LARGE))
        .child(Label::new(
            "The text comes in after the weave.",
            text::BODY_MEDIUM,
        ));
    centered(Weave::new(("block", demo.round), block).radius(radius::FLOATING))
}

fn turn_off(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) {
    demo.on = false;
}

fn note(name: &'static str, lit: bool, cx: &SceneContext) -> gpui::Div {
    let theme = cx.theme();
    let border = if lit {
        theme.accent_text
    } else {
        theme.border.subtle
    };
    div()
        .absolute()
        .w(scaled(96.0))
        .h(scaled(44.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(scaled(radius::CONTROL))
        .border(scaled(stroke::BRAND))
        .border_color(rookery_ui::to_hsla(border))
        .bg(rookery_ui::to_hsla(theme.background.inset))
        .child(Label::new(name, text::BODY_MEDIUM))
}

fn thread(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let demo_handle = cx.entity();
    let at = |x, y| point(scaled(x), scaled(y)).map(|side| side.to_pixels(window.rem_size()));
    let connector = Connector::new(("thread", demo.round), at(120.0, 48.0), at(222.0, 154.0))
        .on_touch(move |_, cx| {
            demo_handle.update(cx, |demo, cx| {
                demo.on = true;
                cx.notify();
            });
        });
    div()
        .relative()
        .size_full()
        .child(connector)
        .child(
            note("Azure jay", true, cx)
                .left(scaled(24.0))
                .top(scaled(24.0)),
        )
        .child(
            note("Araucaria", demo.on, cx)
                .left(scaled(226.0))
                .top(scaled(132.0)),
        )
        .into_any_element()
}

fn arc(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let bands = [
        Color::hex(0xE0B040),
        Color::hex(0x4F9A5A),
        Color::hex(0x3A5F8A),
        Color::hex(0x6A4A7A),
    ];
    div()
        .relative()
        .size_full()
        .bg(rookery_ui::to_hsla(cx.theme().chrome.background))
        .child(Arc::new(("arc", demo.round), bands))
        .into_any_element()
}

fn reveal(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let theme = cx.theme();
    let bird = FlyingBird {
        color: theme.on_accent,
        eye: theme.accent,
    };
    div()
        .size_full()
        .overflow_hidden()
        .child(div().size_full().text_size(scaled(20.0)).child(Reveal::new(
            ("reveal", demo.round),
            bird,
            "hi",
        )))
        .into_any_element()
}

fn with_menu(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    with_mosaic(demo, window, cx);
    let act = |_: &mut Window, _: &mut gpui::App| {};
    let entries: [MenuEntry; 5] = [
        MenuCommand::new("Open").shortcut("↩").on_choose(act).into(),
        MenuCommand::new("Copy")
            .shortcut("⌘C")
            .on_choose(act)
            .into(),
        MenuCommand::new("Move to")
            .icon(Icon::Folder)
            .on_choose(act)
            .into(),
        MenuEntry::Divider,
        MenuCommand::new("Delete")
            .icon(Icon::Trash)
            .intent(rookery_ui::Intent::Destructive)
            .on_choose(act)
            .into(),
    ];
    demo.actors.menu = Some(cx.new(|cx| PopupMenu::new("Actions", entries, cx)));
}

fn unfold(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let menu = demo.actors.menu.iter().map(|menu| {
        let trigger = Button::new("open", "Open menu").on_click(PopupMenu::toggler(menu));
        MenuAnchor::new(trigger, menu)
    });
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .flex_none()
                .p(scaled(space::S12))
                .pb_0()
                .children(menu),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .children(demo.actors.mosaic.clone()),
        )
        .into_any_element()
}

fn sparkle(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    centered(
        IconButton::new("favorite", Icon::Star, "Favorite")
            .state(State::from(demo.on))
            .sparkle()
            .on_click(cx.listener(|demo, _, _, cx| {
                demo.on = !demo.on;
                cx.notify();
            })),
    )
}

fn echo(_: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    in_column(vec![
        ColorSwatch::new("swatch", COLORS[1]).into_any_element(),
        Palette::new("palette", COLORS).into_any_element(),
        PropertyRow::new("dimensions", "Dimensions", "4032 × 3024").into_any_element(),
    ])
}

fn landing(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    centered(
        div().w(scaled(180.0)).child(
            ItemCard::new("card", "azure-jay.jpg", "JPG", Photo::new(0, 120.0))
                .state(State::from(demo.on))
                .on_choose(cx.listener(|demo, _, _, cx| {
                    demo.on = !demo.on;
                    cx.notify();
                })),
        ),
    )
}

fn with_text_field(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    demo.actors.field = Some(cx.new(|cx| TextField::new("Folder name", cx).with_text("Trips", cx)));
}

fn warn(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    if let Some(field) = &demo.actors.field {
        field.update(cx, |field, cx| {
            field.show_error(None, cx);
            field.show_error(Some("A folder with this name already exists.".into()), cx);
        });
    }
}

fn warning(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    centered(
        div()
            .w(scaled(260.0))
            .h(scaled(48.0))
            .children(demo.actors.field.clone()),
    )
}

fn nest(_: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    div()
        .size_full()
        .p(scaled(space::S8))
        .child(
            DropArea::new("area", "Drop files")
                .on_drop(|_, _, _| {})
                .child(EmptyState::new(
                    Icon::Import,
                    "No files yet",
                    "Drop a file here.",
                )),
        )
        .into_any_element()
}

fn fly(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    let mosaic = demo.actors.mosaic.clone();
    if let Some(photo) = mosaic.and_then(|mosaic| mosaic.read(cx).photo(1)) {
        let colors = [photo.color(), COLORS[3], COLORS[5]];
        fly_to(photo.origin(), "trips-folder", colors, window, cx);
    }
}

fn migration(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let count = (8 + demo.round).to_string();
    div()
        .size_full()
        .flex()
        .child(
            div()
                .flex_none()
                .w(scaled(132.0))
                .h_full()
                .p(scaled(space::S8))
                .rounded_l(scaled(radius::FLOATING))
                .bg(rookery_ui::to_hsla(cx.theme().chrome.background))
                .child(NavItem::new("trips-folder", Icon::Folder, "Trips").count(count)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .children(demo.actors.mosaic.clone()),
        )
        .into_any_element()
}

fn fly_again(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    demo.on = !demo.on;
    if demo.on {
        set_brand(cx, COLORFUL, NEW_GLYPH);
    } else {
        set_brand(cx, Brand::NEUTRAL, Glyph::TOWER);
    }
}

fn glyph_flight(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let name = if demo.on { "other" } else { "gallery" };
    centered(div().w(scaled(184.0)).child(Plate::new(name)))
}

fn generate(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) {
    demo.load = match demo.load {
        LoadState::Ready => LoadState::Loading,
        LoadState::Loading => LoadState::Ready,
    };
}

fn murmuration(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let image = Photo::new(4, 212.0).without_corners();
    div()
        .size_full()
        .overflow_hidden()
        .child(Murmuration::new("image", demo.load, "Step 9 of 12", image))
        .into_any_element()
}

fn leap(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let choose = |demo: &mut Demo, new, _: &mut Window, cx: &mut SceneContext| {
        demo.round = new;
        cx.notify();
    };
    let selected = [0, 2, 1][demo.round % 3];
    in_column(vec![
        SegmentedControl::new("view", "View", selected)
            .option_with_icon(Icon::Mosaic, "Mosaic")
            .option_with_icon(Icon::Grid, "Grid")
            .option_with_icon(Icon::List, "List")
            .on_choose(cx.processor(choose))
            .into_any_element(),
        Tabs::new("tabs", "Parts of the item", selected)
            .tab("General")
            .tab("Notes")
            .tab("History")
            .on_choose(cx.processor(choose))
            .into_any_element(),
    ])
}

fn branch(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) -> AnyElement {
    let fold = if demo.on { Fold::Open } else { Fold::Closed };
    let child = |index: usize, name: &'static str| {
        NavItem::new(("child", index), Icon::Folder, name).level(SidebarLevel::Second)
    };
    div()
        .size_full()
        .p(scaled(space::S8))
        .rounded(scaled(radius::FLOATING))
        .bg(rookery_ui::to_hsla(cx.theme().chrome.background))
        .flex()
        .flex_col()
        .gap(scaled(space::S2))
        .child(
            NavItem::new("trips", Icon::Folder, "Trips")
                .count("312")
                .on_click(cx.listener(|demo, _, _, cx| {
                    demo.on = !demo.on;
                    cx.notify();
                })),
        )
        .child(
            Branch::new("children", fold)
                .child(child(0, "Pantanal"))
                .child(child(1, "Mountains"))
                .child(child(2, "Coast")),
        )
        .child(NavItem::new("work", Icon::Folder, "Work").count("96"))
        .into_any_element()
}

fn form(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    change_mosaic(demo, cx, |mosaic, cx| {
        let other = match mosaic.view() {
            ViewMode::Mosaic => ViewMode::List,
            ViewMode::Grid | ViewMode::List => ViewMode::Mosaic,
        };
        mosaic.set_view(other, cx);
    });
}

fn with_preview(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    with_mosaic(demo, window, cx);
    let preview = cx.new(Preview::new);
    if let Some(mosaic) = &demo.actors.mosaic {
        let opened = preview.clone();
        cx.subscribe_in(mosaic, window, move |_, mosaic, event, window, cx| {
            let (MosaicEvent::Opened(index) | MosaicEvent::PreviewRequested(index)) = event else {
                return;
            };
            if let Some(photo) = mosaic.read(cx).photo(*index) {
                opened.update(cx, |preview, cx| preview.open(photo, window, cx));
            }
        })
        .detach();
    }
    demo.actors.preview = Some(preview);
}

fn dive(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    div()
        .size_full()
        .children(demo.actors.mosaic.clone())
        .children(demo.actors.preview.clone())
        .into_any_element()
}

fn with_selected(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    with_mosaic(demo, window, cx);
    change_mosaic(demo, cx, |mosaic, cx| {
        mosaic.set_selection(Selection::from_range(0..4), cx);
    });
}

fn with_notices(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    demo.actors.notices = Some(cx.new(Notices::new));
}

fn notify(demo: &mut Demo, window: &mut Window, cx: &mut SceneContext) {
    if let Some(notices) = &demo.actors.notices {
        notices.update(cx, |notices, cx| {
            if notices.is_open() {
                notices.close(window, cx);
            } else {
                let notice = Notice::new("3 items moved to Trash.").offer("Undo", |_, _| {});
                notices.show(notice, window, cx);
            }
        });
    }
}

fn perch(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    div()
        .relative()
        .size_full()
        .children(demo.actors.notices.clone())
        .into_any_element()
}

fn brood(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let children = (0..4).map(|which| Photo::new(which + demo.round, 80.0));
    centered(
        div()
            .w(scaled(280.0))
            .child(Brood::new(("brood", demo.round), 2).children(children)),
    )
}

fn breathe(_: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let cards = (0..3_usize).map(|which| {
        div().flex_1().child(
            PlaceholderCard::new(("waiting", which), 120.0).describe(if which == 1 {
                "Searching"
            } else {
                ""
            }),
        )
    });
    let cards: Vec<_> = cards.collect();
    centered(
        div()
            .w_full()
            .flex()
            .gap(scaled(space::S12))
            .children(cards),
    )
}

fn sing(demo: &mut Demo, _: &mut Window, cx: &mut SceneContext) {
    demo.volumes = volumes(0);
    cx.spawn(async move |demo, cx| {
        for step in 1.. {
            cx.background_executor()
                .timer(Duration::from_millis(180))
                .await;
            let view_closed = demo
                .update(cx, |demo, cx| {
                    demo.volumes = volumes(step);
                    cx.notify();
                })
                .is_err();
            if view_closed {
                return;
            }
        }
    })
    .detach();
}

fn volumes(step: usize) -> Vec<f32> {
    (0..BARS)
        .map(|bar| {
            let wave = (bar as f32 * 0.7 + step as f32 * 1.9).sin();
            let breath = (step as f32 * 0.8 + bar as f32 * 0.13).cos();
            (0.5 + 0.35 * wave + 0.25 * breath).clamp(0.05, 1.0)
        })
        .collect()
}

fn song(demo: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    let volumes = demo.volumes.clone();
    in_column(vec![
        SoundBars::new("playing", "Azure jay song", Playback::Playing, volumes)
            .time("0:42")
            .into_any_element(),
        SoundBars::new("paused", "Paused song", Playback::Paused, self::volumes(3))
            .time("1:20")
            .into_any_element(),
    ])
}

fn trill(_: &mut Demo, _: &mut Window, _: &mut SceneContext) -> AnyElement {
    centered(TypingDots::new(
        "thinking",
        "Thinking",
        [COLORS[0], COLORS[3], COLORS[4]],
    ))
}
