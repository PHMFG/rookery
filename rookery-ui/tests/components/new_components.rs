use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, Modifiers, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::Color;
use rookery_ui::{
    ColorSwatch, Meter, Palette, ScrollBar, ScrollMetrics, Slider, TextArea, TextFieldEvent,
    actions,
};

use crate::support::{EventLog, build, click, draw, place, press_key, remember, tree};

fn with_area(cx: &mut TestAppContext) -> (Entity<TextArea>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let area = cx.new(|cx| TextArea::new("Notes", cx).rows(2, 4));
        cx.subscribe(&area, move |_, event, _| {
            if *event == TextFieldEvent::Confirmed {
                log.annotate("confirmed");
            }
        })
        .detach();
        area.focus_handle(cx).focus(window, cx);
        kept = Some(area.clone());
        Box::new(move |_, _| {
            div()
                .w(px(200.0))
                .debug_selector(|| "area".into())
                .child(area.clone())
        })
    });
    (kept.expect("the area was built"), events, cx)
}

fn text(area: &Entity<TextArea>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| area.read(cx).text(cx).to_owned())
}

#[gpui::test]
fn enter_breaks_the_line_and_cmd_enter_confirms(cx: &mut TestAppContext) {
    let (area, events, cx) = with_area(cx);
    cx.simulate_input("one");
    press_key(cx, "enter");
    cx.simulate_input("two");
    assert_eq!(text(&area, cx), "one\ntwo");
    assert!(events.events().is_empty());
    press_key(cx, "cmd-enter");
    assert_eq!(events.events(), ["confirmed"]);
    assert_eq!(text(&area, cx), "one\ntwo");
}

#[gpui::test]
fn arrows_go_up_and_down_keeping_the_column(cx: &mut TestAppContext) {
    let (area, _, cx) = with_area(cx);
    cx.simulate_input("abcd");
    press_key(cx, "enter");
    cx.simulate_input("x");
    press_key(cx, "enter");
    cx.simulate_input("efgh");
    cx.run_until_parked();
    press_key(cx, "left up up");
    cx.simulate_input("1");
    assert_eq!(text(&area, cx), "abc1d\nx\nefgh");
    press_key(cx, "up");
    cx.simulate_input("2");
    assert_eq!(text(&area, cx), "2abc1d\nx\nefgh");
}

#[gpui::test]
fn cmd_arrow_goes_to_the_ends_of_the_line_and_of_the_text(cx: &mut TestAppContext) {
    let (area, _, cx) = with_area(cx);
    cx.simulate_input("one");
    press_key(cx, "enter");
    cx.simulate_input("two");
    cx.run_until_parked();
    press_key(cx, "cmd-left");
    cx.simulate_input("[");
    press_key(cx, "cmd-right");
    cx.simulate_input("]");
    press_key(cx, "cmd-up");
    cx.simulate_input("<");
    press_key(cx, "cmd-down");
    cx.simulate_input(">");
    assert_eq!(text(&area, cx), "<one\n[two]>");
}

#[gpui::test]
fn copy_paste_and_undo_keep_the_line_breaks(cx: &mut TestAppContext) {
    let (area, _, cx) = with_area(cx);
    cx.simulate_input("a");
    press_key(cx, "enter");
    cx.simulate_input("b");
    cx.run_until_parked();
    cx.dispatch_action(actions::SelectAll);
    cx.dispatch_action(actions::CopyText);
    press_key(cx, "cmd-down enter");
    cx.dispatch_action(actions::PasteText);
    assert_eq!(text(&area, cx), "a\nb\na\nb");
    cx.dispatch_action(actions::Undo);
    assert_eq!(text(&area, cx), "a\nb\n");
    let node = tree(cx).node("MultilineTextInput", "Notes");
    assert_eq!(node.value(), "a\nb\n");
}

#[gpui::test]
fn deleting_to_the_start_of_the_line_leaves_the_one_above(cx: &mut TestAppContext) {
    let (area, _, cx) = with_area(cx);
    cx.simulate_input("one");
    press_key(cx, "enter");
    cx.simulate_input("two");
    cx.run_until_parked();
    press_key(cx, "cmd-backspace");
    assert_eq!(text(&area, cx), "one\n");
}

#[gpui::test]
fn the_area_grows_with_the_text_up_to_the_limit(cx: &mut TestAppContext) {
    let (_, _, cx) = with_area(cx);
    let height = |cx: &mut VisualTestContext| f32::from(place(cx, "area").size.height);
    assert_eq!(height(cx), 44.0);
    for _ in 0..2 {
        press_key(cx, "enter");
    }
    cx.run_until_parked();
    assert_eq!(height(cx), 62.0);
    for _ in 0..9 {
        press_key(cx, "enter");
    }
    cx.run_until_parked();
    assert_eq!(height(cx), 80.0);
}

#[gpui::test]
fn click_and_drag_select_across_lines(cx: &mut TestAppContext) {
    let (area, _, cx) = with_area(cx);
    cx.simulate_input("abcd");
    press_key(cx, "enter");
    cx.simulate_input("efgh");
    cx.run_until_parked();
    let corner = place(cx, "area").origin;
    let start = corner + point(px(8.0), px(10.0));
    let end = corner + point(px(190.0), px(30.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.simulate_input("z");
    assert_eq!(text(&area, cx), "z");
}

#[gpui::test]
fn the_slider_follows_the_hand_and_the_arrows(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let value = cx.new(|_| 180.0_f32);
        Box::new(move |_, cx| {
            let (current, kept) = (*value.read(cx), value.clone());
            div()
                .debug_selector(|| "columns".into())
                .w(px(212.0))
                .child(
                    Slider::new("d", "Columns", current, 120.0..=320.0)
                        .step(10.0)
                        .describe(|value| format!("{value:.0} points"))
                        .on_change(move |new, _, cx| remember(&kept, new, cx)),
                )
        })
    });
    let value = |cx: &mut VisualTestContext| tree(cx).node("Slider", "Columns").value().to_owned();
    assert_eq!(value(cx), "180 points");
    let middle = place(cx, "columns").center();
    cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::default());
    assert_eq!(value(cx), "220 points");
    cx.simulate_mouse_move(
        middle + point(px(20.0), px(90.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(value(cx), "240 points");
    cx.simulate_mouse_up(middle, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(middle, None, Modifiers::default());
    assert_eq!(value(cx), "240 points");
    press_key(cx, "right shift-left end");
    assert_eq!(value(cx), "320 points");
    press_key(cx, "home");
    assert_eq!(value(cx), "120 points");
}

#[gpui::test]
fn meter_changes_by_click_arrow_and_number(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let note = cx.new(|_| 2_u8);
        Box::new(move |_, cx| {
            let (current, kept) = (*note.read(cx), note.clone());
            div().debug_selector(|| "rating".into()).child(
                Meter::new("m", "Rating", current)
                    .on_change(move |new, _, cx| remember(&kept, new, cx)),
            )
        })
    });
    let note = |cx: &mut VisualTestContext| tree(cx).node("Slider", "Rating").value().to_owned();
    assert_eq!(note(cx), "2 of 5");
    let fourth = place(cx, "rating").origin + point(px(3.0 * 14.0 + 6.0), px(3.0));
    cx.simulate_click(fourth, Modifiers::default());
    assert_eq!(note(cx), "4 of 5");
    press_key(cx, "right right");
    assert_eq!(note(cx), "5 of 5");
    press_key(cx, "1");
    assert_eq!(note(cx), "1 of 5");
}

#[gpui::test]
fn display_only_meter_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| Meter::new("m", "Similarity", 3));
    let node = tree(cx).node("Meter", "Similarity");
    assert_eq!(node.value(), "3 of 5");
    assert!(!node.is_interactive());
}

#[gpui::test]
fn clicking_the_color_copies_the_code(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .w(px(240.0))
            .child(
                div()
                    .debug_selector(|| "swatch".into())
                    .w(px(24.0))
                    .child(ColorSwatch::new("a", Color::hex(0x3A5F8A))),
            )
            .child(Palette::new(
                "p",
                (0..9).map(|part| Color::hex(0x101010 * (part + 1))),
            ))
    });
    click(cx, "swatch");
    let copied = |cx: &mut VisualTestContext| {
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default()
    };
    assert_eq!(copied(cx), "#3A5F8A");
    press_key(cx, "tab enter");
    assert_eq!(copied(cx), "#101010");
    let pieces = tree(cx)
        .nodes()
        .iter()
        .filter(|node| node.name().starts_with("Copy #"))
        .count();
    assert_eq!(pieces, 1 + 6);
}

#[gpui::test]
fn the_scroll_bar_moves_the_list_and_says_the_position(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let position = cx.new(|_| 0.0_f64);
        Box::new(move |_, cx| {
            let (current, kept) = (*position.read(cx), position.clone());
            let scroll = ScrollMetrics {
                position: current,
                visible: 100.0,
                total: 1000.0,
            };
            div()
                .id("list")
                .debug_selector(|| "list".into())
                .relative()
                .size(px(104.0))
                .on_click(|_, _, _| {})
                .child(
                    ScrollBar::new("b", scroll)
                        .on_scroll(move |new, _, cx| remember(&kept, new, cx)),
                )
        })
    });
    let position = |cx: &mut VisualTestContext| {
        tree(cx)
            .node("ScrollBar", "Scroll")
            .number()
            .expect("the bar says where it is")
    };
    assert_eq!(position(cx), 0.0);
    let track = place(cx, "list");
    let midpoint = point(track.right() - px(4.0), track.center().y);
    cx.simulate_mouse_down(midpoint, MouseButton::Left, Modifiers::default());
    let before = position(cx);
    assert!((before - 450.0).abs() < 1.0, "{before}");
    let below = point(midpoint.x, track.bottom() + px(50.0));
    cx.simulate_mouse_move(below, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::default());
    assert_eq!(position(cx), 900.0);
}
