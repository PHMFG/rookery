use std::path::PathBuf;

use gpui::{
    AppContext, Entity, ExternalPaths, FileDropEvent, InteractiveElement, Modifiers, ParentElement,
    Styled, TestAppContext, VisualTestContext, div, point, px, size,
};
use rookery_ui::{
    Button, DropArea, Host, Icon, IconButton, ItemCard, NavItem, Overlay, Plate, PropertyRow,
    WindowFrame,
};

use crate::support::{EventLog, build, click, click_times, draw, place, press_key, remember, tree};

const HEIGHT: f32 = 600.0;
const NARROW_WIDTH: f32 = 700.0;
const MARGIN: f32 = 8.0;
const PLATE_WIDTH: f32 = 184.0;
const INSET: f32 = 4.0;

fn with_window_frame(cx: &mut TestAppContext) -> (Entity<Overlay>, &mut VisualTestContext) {
    let overlay = cx.new(|_| Overlay::Nothing);
    let kept = overlay.clone();
    let cx = build(cx, move |_, _| {
        Box::new(move |_, cx| {
            let (open, collapse) = (kept.clone(), kept.clone());
            let button = Button::new("abrir", "Barra").on_click(move |_, _, cx| {
                let new = match open.read(cx) {
                    Overlay::Sidebar => Overlay::Nothing,
                    Overlay::Nothing | Overlay::Inspector => Overlay::Sidebar,
                };
                remember(&open, new, cx);
            });
            let frame = WindowFrame::new(Plate::new("galeria"), div())
                .in_sidebar(NavItem::new("tudo", Icon::Library, "Tudo"))
                .tool(div().debug_selector(|| "abrir".into()).child(button))
                .inspector(PropertyRow::new("formato", "Formato", "PNG"))
                .overlay(*kept.read(cx))
                .on_collapse(move |_, cx| remember(&collapse, Overlay::Nothing, cx));
            div().absolute().inset_0().child(frame)
        })
    });
    (overlay, cx)
}

fn widen(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(HEIGHT)));
    cx.run_until_parked();
}

fn regions(cx: &mut VisualTestContext) -> [bool; 2] {
    let tree = tree(cx);
    [
        ("Navigation", "Barra lateral"),
        ("Complementary", "Inspetor"),
    ]
    .map(|(role, name)| tree.find(role, name).is_some())
}

#[gpui::test]
fn window_frame_collapses_the_inspector_and_then_the_sidebar(cx: &mut TestAppContext) {
    let (_, cx) = with_window_frame(cx);
    for (width, expected) in [
        (1200.0, [true, true]),
        (900.0, [true, false]),
        (NARROW_WIDTH, [false, false]),
        (400.0, [false, false]),
    ] {
        widen(width, cx);
        assert_eq!(regions(cx), expected, "com {width} de largura");
        tree(cx).node("Main", "Conteúdo");
        tree(cx).node("Toolbar", "Ferramentas");
    }
}

#[gpui::test]
fn the_overlay_sidebar_closes_with_esc_and_with_a_click_outside(cx: &mut TestAppContext) {
    let (overlay, cx) = with_window_frame(cx);
    widen(NARROW_WIDTH, cx);
    let is_open = |cx: &mut VisualTestContext| cx.update(|_, cx| *overlay.read(cx));
    click(cx, "abrir");
    assert_eq!(regions(cx), [true, false]);
    press_key(cx, "escape");
    assert_eq!(is_open(cx), Overlay::Nothing);
    let button = place(cx, "abrir").center();
    cx.simulate_click(button, Modifiers::default());
    assert_eq!(is_open(cx), Overlay::Sidebar);
    cx.simulate_click(
        point(px(NARROW_WIDTH - 40.0), px(HEIGHT / 2.0)),
        Modifiers::default(),
    );
    assert_eq!(is_open(cx), Overlay::Nothing);
}

#[gpui::test]
fn compact_plate_takes_the_top(cx: &mut TestAppContext) {
    let (_, cx) = with_window_frame(cx);
    widen(400.0, cx);
    tree(cx).node("Banner", "galeria");
    widen(1200.0, cx);
    tree(cx).node("Banner", "galeria");
}

fn with_corner_button(cx: &mut TestAppContext) -> (EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let button = |name: &'static str, icon| {
            let button = IconButton::new(name, icon, name)
                .on(Host::Plate)
                .on_click(events.on_click(name));
            div().debug_selector(|| name.into()).child(button)
        };
        let plate = Plate::new("galeria")
            .in_corner(button("recolher", Icon::Sidebar))
            .action(button("nova", Icon::Plus));
        div()
            .absolute()
            .inset_0()
            .child(WindowFrame::new(plate, div()))
    });
    (log, cx)
}

#[gpui::test]
fn corner_button_sits_above_the_others_in_line_with_the_window_buttons(cx: &mut TestAppContext) {
    let (log, cx) = with_corner_button(cx);
    widen(1200.0, cx);
    let (corner, other) = (place(cx, "recolher"), place(cx, "nova"));
    let on_plate = point(px(MARGIN + PLATE_WIDTH - INSET), px(MARGIN + INSET));
    assert_eq!(corner.top_right(), on_plate);
    assert!(corner.bottom() <= other.top());
    click(cx, "recolher");
    click(cx, "nova");
    assert_eq!(log.events(), ["recolher", "nova"]);
}

#[gpui::test]
fn on_a_one_row_plate_the_corner_button_is_the_last(cx: &mut TestAppContext) {
    let (log, cx) = with_corner_button(cx);
    widen(400.0, cx);
    let (corner, other) = (place(cx, "recolher"), place(cx, "nova"));
    assert_eq!(corner.center().y, other.center().y);
    assert!(other.right() <= corner.left());
    click(cx, "recolher");
    assert_eq!(log.events(), ["recolher"]);
}

fn with_card(cx: &mut TestAppContext) -> (EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let more =
            IconButton::new("mais", Icon::Options, "Mais ações").on_click(events.on_click("mais"));
        let card = ItemCard::new("cartao", "gralha", "PNG", div().h(px(100.0)))
            .action(div().debug_selector(|| "mais".into()).child(more))
            .on_choose(events.on_click("escolheu"))
            .on_open(events.on_action("abriu"));
        div()
            .w(px(200.0))
            .debug_selector(|| "cartao".into())
            .child(card)
    });
    (log, cx)
}

#[gpui::test]
fn a_card_action_appears_with_the_mouse_and_does_not_select_the_item(cx: &mut TestAppContext) {
    let (log, cx) = with_card(cx);
    let middle = place(cx, "cartao").center();
    cx.simulate_mouse_move(middle, None, Modifiers::default());
    click(cx, "mais");
    assert_eq!(log.events(), ["mais"]);
}

#[gpui::test]
fn a_card_selects_with_one_click_and_opens_with_two(cx: &mut TestAppContext) {
    let (log, cx) = with_card(cx);
    click_times(cx, "cartao", 2);
    assert_eq!(log.events(), ["escolheu", "abriu"]);
}

#[gpui::test]
fn a_card_selects_with_space_opens_with_enter_and_shows_actions_on_focus(cx: &mut TestAppContext) {
    let (log, cx) = with_card(cx);
    press_key(cx, "tab space enter");
    assert_eq!(log.events(), ["escolheu", "abriu"]);
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Mais ações");
    press_key(cx, "enter");
    assert_eq!(log.events(), ["escolheu", "abriu", "mais"]);
}

fn drag_file(cx: &mut VisualTestContext, mark: &'static str) {
    let position = place(cx, mark).center();
    let paths = ExternalPaths([PathBuf::from("gralha.png")].into_iter().collect());
    cx.simulate_event(FileDropEvent::Entered { position, paths });
    cx.simulate_event(FileDropEvent::Pending { position });
}

fn drop_file(cx: &mut VisualTestContext, mark: &'static str) {
    drag_file(cx, mark);
    let position = place(cx, mark).center();
    cx.simulate_event(FileDropEvent::Submit { position });
}

#[gpui::test]
fn the_area_and_the_sidebar_item_accept_files(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let annotate = |on: &'static str| {
            let events = events.clone();
            move |files: &[PathBuf], _: &mut _, _: &mut _| {
                events.annotate(format!("{on}: {}", files[0].display()));
            }
        };
        div()
            .w(px(300.0))
            .child(
                div()
                    .debug_selector(|| "pasta".into())
                    .child(NavItem::new("pasta", Icon::Folder, "Fotos").on_drop(annotate("pasta"))),
            )
            .child(
                div()
                    .h(px(200.0))
                    .debug_selector(|| "area".into())
                    .child(DropArea::new("area", "Soltar arquivos").on_drop(annotate("área"))),
            )
    });
    drop_file(cx, "pasta");
    drop_file(cx, "area");
    assert_eq!(log.events(), ["pasta: gralha.png", "área: gralha.png"]);
}
