use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px, size,
};
use rookery_tokens::{ColorMode, duration, neutral};
use rookery_ui::{
    AnimatedList, Axis, Button, CheckState, Checkbox, Dialog, DialogAnswer, DropArea, Icon,
    IconButton, ItemCard, MenuAnchor, MenuCommand, Mosaic, MosaicEvent, Motion, NavItem, Notice,
    Notices, PlaceholderCard, Plate, PopupMenu, Preview, ProgressBar, SegmentedControl, Selection,
    Stage, Switch, SwitchState, Tabs, TagChip, TextField, ThemeExt, Tile, TileSource, TypingDots,
    ViewMode, WindowFrame, fly_to, set_color_mode, set_motion,
};

use crate::support::{
    EventLog, advance, build, build_without_reader, click, draw, place, press_key, remember,
    requested_frames, tree, with_motion,
};

const LONG_ENOUGH: Duration = Duration::from_secs(3);

#[gpui::test]
fn idle_screen_requests_no_frames(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .child(Button::new("a", "Importar"))
            .child(IconButton::new("b", Icon::Star, "Favorito").sparkle())
            .child(Switch::new("c", "Som", SwitchState::On))
            .child(Checkbox::new("d", "Todos", CheckState::Checked))
            .child(
                SegmentedControl::new("e", "Vista", 1)
                    .option("Um")
                    .option("Dois"),
            )
            .child(Tabs::new("f", "Partes", 0).tab("Um").tab("Dois"))
            .child(ProgressBar::new("g", "Importando", 0.4))
            .child(ItemCard::new("h", "gralha", "PNG", div().h(px(40.0))))
            .child(DropArea::new("i", "Soltar"))
            .child(AnimatedList::new("j", Axis::Horizontal).child(
                "k",
                neutral::N100,
                TagChip::new("k", "azul"),
            ))
    });
    with_motion(cx);
    advance(cx, LONG_ENOUGH);
    assert_eq!(requested_frames(cx), 0);
}

#[gpui::test]
fn hover_requests_frames_and_then_stops(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Button::new("a", "Importar"))
    });
    with_motion(cx);
    let middle = place(cx, "botao").center();
    cx.simulate_mouse_move(middle, None, Modifiers::default());
    assert!(requested_frames(cx) > 0);
    advance(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(requested_frames(cx), 0);
    cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::default());
    assert!(requested_frames(cx) > 0);
    advance(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(requested_frames(cx), 0);
}

#[gpui::test]
fn with_reduced_motion_nothing_asks_for_frames(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Button::new("a", "Importar"))
            .child(PlaceholderCard::new("b", 80.0).describe("Procurando"))
            .child(TypingDots::new("c", "Pensando", [neutral::N300; 3]))
    });
    click(cx, "botao");
    cx.executor().advance_clock(LONG_ENOUGH);
    cx.run_until_parked();
    assert_eq!(requested_frames(cx), 0);
}

#[gpui::test]
fn the_wait_pauses_when_the_window_loses_focus(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        PlaceholderCard::new("b", 80.0).describe("Procurando")
    });
    with_motion(cx);
    assert_eq!(
        requested_frames(cx),
        0,
        "nada aparece antes de meio segundo"
    );
    advance(cx, Duration::from_secs(1));
    assert!(requested_frames(cx) > 0);
    cx.deactivate_window();
    advance(cx, duration::BEAT * 3);
    assert_eq!(requested_frames(cx), 0);
    cx.update(|window, _| window.activate_window());
    advance(cx, duration::BEAT);
    assert!(requested_frames(cx) > 0);
}

#[gpui::test]
fn command_runs_on_click_and_does_not_wait_for_the_motion(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = build(cx, move |_, cx| {
        let annotate = log.on_action("abriu");
        let entries = [MenuCommand::new("Abrir").on_choose(annotate).into()];
        let menu = cx.new(|cx| PopupMenu::new("Ações", entries, cx));
        Box::new(move |_, _| {
            let trigger = Button::new("m", "Ações").on_click(PopupMenu::toggler(&menu));
            div()
                .debug_selector(|| "gatilho".into())
                .child(MenuAnchor::new(trigger, &menu))
        })
    });
    with_motion(cx);
    click(cx, "gatilho");
    let button = place(cx, "gatilho");
    let first = button.bottom_left() + point(px(40.0), px(4.0 + 5.0 + 14.0));
    cx.simulate_click(first, Modifiers::default());
    assert_eq!(events.events(), ["abriu"]);
}

#[gpui::test]
fn a_closed_notice_leaves_the_tree_and_finishes_going_down(cx: &mut TestAppContext) {
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let notices = cx.new(Notices::new);
        kept = Some(notices.clone());
        Box::new(move |_, _| div().size_full().child(notices.clone()))
    });
    let notices = kept.expect("os avisos foram montados");
    with_motion(cx);
    cx.update(|window, cx| {
        notices.update(cx, |notices, cx| {
            notices.show(Notice::new("3 itens movidos."), window, cx);
        });
    });
    tree(cx).node("Status", "3 itens movidos.");
    advance(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(requested_frames(cx), 0);
    cx.update(|window, cx| notices.update(cx, |notices, cx| notices.close(window, cx)));
    assert!(tree(cx).find("Status", "3 itens movidos.").is_none());
    assert!(requested_frames(cx) > 0);
    advance(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(requested_frames(cx), 0);
}

#[gpui::test]
fn dialog_accepts_the_click_before_it_finishes_opening(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let dialog = cx.new(|cx| Dialog::new("Criar?", "Aparece na barra.", "Criar", cx));
        cx.subscribe(&dialog, move |_, feedback: &DialogAnswer, _| {
            log.annotate(format!("{feedback:?}"));
        })
        .detach();
        kept = Some(dialog.clone());
        Box::new(move |_, _| div().size_full().child(dialog.clone()))
    });
    let dialog = kept.expect("o diálogo foi montado");
    with_motion(cx);
    cx.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.open(window, cx)));
    let screen = cx.update(|window, _| window.viewport_size());
    let panel_corner = point(screen.width / 2.0 + px(220.0), screen.height / 2.0);
    let confirm = panel_corner + point(px(-40.0), px(28.0));
    cx.simulate_click(confirm, Modifiers::default());
    assert_eq!(events.events(), ["Confirmed"]);
}

#[gpui::test]
fn the_preview_opens_the_photo_from_the_screen_and_returns_focus_on_close(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    with_motion(cx);
    let preview = cx.update(|_, cx| cx.new(Preview::new));
    cx.update(|window, cx| {
        assert!(
            mosaic.read(cx).photo(90).is_none(),
            "fora da tela não há foto"
        );
        let photo = mosaic.read(cx).photo(1).expect("a foto está na tela");
        preview.update(cx, |preview, cx| preview.open(photo, window, cx));
        assert!(preview.read(cx).is_open());
        assert!(!mosaic.focus_handle(cx).is_focused(window));
        preview.update(cx, |preview, cx| preview.close(window, cx));
        assert!(!preview.read(cx).is_open());
        assert!(mosaic.focus_handle(cx).is_focused(window));
    });
}

struct PhotoTiles {
    names: Vec<usize>,
}

impl PhotoTiles {
    fn new(names: impl IntoIterator<Item = usize>) -> Arc<Self> {
        Arc::new(Self {
            names: names.into_iter().collect(),
        })
    }
}

impl TileSource for PhotoTiles {
    fn total(&self) -> usize {
        self.names.len()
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

    fn name(&self, index: usize) -> String {
        format!("foto {}", self.names[index])
    }

    fn format(&self, _index: usize) -> String {
        "PNG".to_owned()
    }
}

fn with_mosaic(cx: &mut TestAppContext) -> (Entity<Mosaic>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let mosaic = cx.new(|cx| Mosaic::new(PhotoTiles::new(0..100), cx));
        cx.subscribe(&mosaic, move |mosaic, event, cx| {
            if *event == MosaicEvent::SelectionChanged {
                let selected: Vec<_> = mosaic.read(cx).selection().indices().collect();
                log.annotate(format!("{selected:?}"));
            }
        })
        .detach();
        mosaic.focus_handle(cx).focus(window, cx);
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            div()
                .debug_selector(|| "mosaico".into())
                .w(px(600.0))
                .h(px(400.0))
                .child(mosaic.clone())
        })
    });
    (kept.expect("o mosaico foi montado"), events, cx)
}

fn in_mosaic(cx: &mut VisualTestContext, x: f32, y: f32) -> Point<Pixels> {
    place(cx, "mosaico").origin + point(px(x), px(y))
}

#[gpui::test]
fn removing_swaps_the_source_at_once_and_a_click_finds_the_neighbor(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    with_motion(cx);
    cx.update(|_, cx| {
        mosaic.update(cx, |mosaic, cx| {
            mosaic.remove(&Selection::only(0), PhotoTiles::new(1..100), cx);
        });
    });
    assert!(tree(cx).find("ListBoxOption", "foto 0").is_none());
    let second_position = in_mosaic(cx, 300.0, 100.0);
    cx.simulate_click(second_position, Modifiers::default());
    assert_eq!(events.events(), ["[0]"]);
    advance(cx, LONG_ENOUGH);
    assert_eq!(requested_frames(cx), 0);
    let its_position = in_mosaic(cx, 100.0, 100.0);
    cx.simulate_click(its_position, Modifiers::default());
    assert_eq!(events.events(), ["[0]"]);
}

#[gpui::test]
fn highlighting_matches_allows_clicking_a_match_before_the_rearrange(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    with_motion(cx);
    cx.update(|_, cx| {
        mosaic.update(cx, |mosaic, cx| {
            let evens: Vec<usize> = (0..100).step_by(2).collect();
            mosaic.highlight_matches(PhotoTiles::new(evens), |new| Some(new * 2), cx);
        });
    });
    let third = in_mosaic(cx, 500.0, 100.0);
    cx.simulate_click(third, Modifiers::default());
    assert_eq!(events.events(), ["[1]"]);
    let second = in_mosaic(cx, 300.0, 100.0);
    cx.simulate_click(second, Modifiers::default());
    assert_eq!(events.events(), ["[1]", "[]"]);
    advance(cx, LONG_ENOUGH);
    assert_eq!(requested_frames(cx), 0);
    cx.simulate_click(second, Modifiers::default());
    assert_eq!(events.events().last().map(String::as_str), Some("[1]"));
}

#[gpui::test]
fn switching_to_list_animates_and_stops_with_one_row_per_item(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    with_motion(cx);
    cx.update(|_, cx| {
        mosaic.update(cx, |mosaic, cx| mosaic.set_view(ViewMode::List, cx));
    });
    assert!(requested_frames(cx) > 0);
    advance(cx, Duration::from_secs(1));
    assert_eq!(requested_frames(cx), 0);
    let third_row = in_mosaic(cx, 400.0, 12.0 + 36.0 * 2.5);
    cx.simulate_click(third_row, Modifiers::default());
    assert_eq!(events.events(), ["[2]"]);
    press_key(cx, "down down");
    assert_eq!(events.events().last().map(String::as_str), Some("[4]"));
}

#[gpui::test]
fn dragging_from_the_gap_selects_whatever_the_rectangle_touches(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    let selected = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| mosaic.read(cx).selection().indices().collect::<Vec<_>>())
    };
    let gap = in_mosaic(cx, 5.0, 5.0);
    cx.simulate_mouse_down(gap, MouseButton::Left, Modifiers::default());
    let to = in_mosaic(cx, 300.0, 100.0);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    assert_eq!(selected(cx), [0, 1]);
    let more = in_mosaic(cx, 300.0, 300.0);
    cx.simulate_mouse_move(more, MouseButton::Left, Modifiers::default());
    assert_eq!(selected(cx), [0, 1, 3, 4]);
    let minus = in_mosaic(cx, 100.0, 100.0);
    cx.simulate_mouse_move(minus, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(minus, MouseButton::Left, Modifiers::default());
    assert_eq!(selected(cx), [0]);
    cx.simulate_mouse_move(more, None, Modifiers::default());
    assert_eq!(selected(cx), [0]);
}

#[gpui::test]
fn changing_the_theme_neither_loses_focus_nor_acts_twice(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build_without_reader(cx, |window, cx| {
        let field = cx.new(|cx| TextField::new("Nome", cx));
        field.focus_handle(cx).focus(window, cx);
        let screen = cx.new(|_| PaintFrame {
            field: field.clone(),
            log,
        });
        kept = Some(field);
        let stage = cx.new(|cx| Stage::new(screen, window, cx));
        Box::new(move |_, _| div().size(px(400.0)).child(stage.clone()))
    });
    let field = kept.expect("o campo foi montado");
    with_motion(cx);
    cx.update(|_, cx| set_color_mode(cx, ColorMode::Dark));
    cx.run_until_parked();
    assert!(requested_frames(cx) > 0);
    cx.simulate_input("oi");
    assert_eq!(cx.update(|_, cx| field.read(cx).text(cx).to_owned()), "oi");
    click(cx, "botao");
    assert_eq!(events.events(), ["clicou"]);
    advance(cx, duration::CROSSING + duration::BEAT * 2);
    assert_eq!(requested_frames(cx), 0);
    assert_eq!(cx.update(|_, cx| cx.theme().mode), ColorMode::Dark);
}

struct PaintFrame {
    field: Entity<TextField>,
    log: EventLog,
}

impl gpui::Render for PaintFrame {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child(self.field.clone())
            .child(
                div()
                    .debug_selector(|| "botao".into())
                    .child(Button::new("b", "Clicar").on_click(self.log.on_click("clicou"))),
            )
    }
}

#[gpui::test]
fn the_folder_count_only_changes_when_the_cells_land(cx: &mut TestAppContext) {
    let count = cx.new(|_| "8");
    let kept = count.clone();
    let cx = build(cx, move |window, cx| {
        let bar = cx.new(|_| Sidebar { count: kept });
        let stage = cx.new(|cx| Stage::new(bar, window, cx));
        Box::new(move |_, _| div().size(px(400.0)).child(stage.clone()))
    });
    with_motion(cx);
    let counted =
        |cx: &mut VisualTestContext| tree(cx).node("Button", "Viagens").value().to_owned();
    assert_eq!(counted(cx), "8");
    cx.update(|window, cx| {
        let card = Bounds::new(point(px(200.0), px(200.0)), size(px(100.0), px(80.0)));
        fly_to(card, "viagens", [neutral::N300; 3], window, cx);
        remember(&count, "9", cx);
    });
    assert_eq!(counted(cx), "8");
    advance(cx, duration::CROSSING + duration::BEAT);
    assert_eq!(counted(cx), "9");
    advance(cx, duration::NOTICE * 2 + duration::BEAT);
    assert_eq!(requested_frames(cx), 0);
}

struct Sidebar {
    count: Entity<&'static str>,
}

impl gpui::Render for Sidebar {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
            .size_full()
            .child(NavItem::new("viagens", Icon::Folder, "Viagens").count(*self.count.read(cx)))
    }
}

#[gpui::test]
fn collapsing_the_sidebar_animates_and_removes_it_from_the_tree(cx: &mut TestAppContext) {
    use rookery_ui::ColumnState;
    let column = cx.new(|_| ColumnState::Open);
    let kept = column.clone();
    let cx = build(cx, move |_, _| {
        Box::new(move |_, cx| {
            let frame = WindowFrame::new(Plate::new("galeria"), div())
                .in_sidebar(NavItem::new("tudo", Icon::Library, "Tudo"))
                .sidebar_column(*kept.read(cx));
            div().absolute().inset_0().child(frame)
        })
    });
    cx.simulate_resize(size(px(1200.0), px(600.0)));
    with_motion(cx);
    let bar = |cx: &mut VisualTestContext| tree(cx).find("Navigation", "Barra lateral").is_some();
    assert!(bar(cx));
    cx.update(|_, cx| remember(&column, ColumnState::Collapsed, cx));
    assert!(requested_frames(cx) > 0);
    advance(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(requested_frames(cx), 0);
    assert!(!bar(cx));
}

#[gpui::test]
fn app_can_force_the_motion(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Button::new("a", "Importar"))
    });
    for (motion, moves) in [(Motion::Full, true), (Motion::Reduced, false)] {
        cx.update(|_, cx| set_motion(cx, motion));
        cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::default());
        advance(cx, LONG_ENOUGH);
        let middle = place(cx, "botao").center();
        cx.simulate_mouse_move(middle, None, Modifiers::default());
        assert_eq!(requested_frames(cx) > 0, moves, "{motion:?}");
    }
}
