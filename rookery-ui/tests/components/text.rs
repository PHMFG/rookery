use std::time::Duration;

use gpui::{
    AppContext, ClipboardItem, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_ui::{
    NumberChanged, NumberField, SearchBox, SearchBoxMode, Searched, TextField, TextFieldEvent,
};

use crate::support::{EventLog, build, click_times, place, press_key, tree};

const LETTER_WIDTH: f32 = 13.0 * 0.6;

fn with_text_field<'a>(
    cx: &'a mut TestAppContext,
    text: &'static str,
) -> (Entity<TextField>, EventLog, &'a mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let field = cx.new(|cx| TextField::new("Name", cx).with_text(text, cx));
        cx.subscribe(&field, move |_, event, _| {
            if *event == TextFieldEvent::Confirmed {
                log.annotate("confirmed");
            }
        })
        .detach();
        field.focus_handle(cx).focus(window, cx);
        kept = Some(field.clone());
        Box::new(move |_, _| {
            div()
                .w(px(200.0))
                .debug_selector(|| "field".into())
                .child(field.clone())
        })
    });
    let field = kept.expect("the field was built");
    (field, events, cx)
}

fn text(field: &Entity<TextField>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| field.read(cx).text(cx).to_owned())
}

#[gpui::test]
fn types_deletes_and_moves_by_letter_and_word(cx: &mut TestAppContext) {
    let (field, _, cx) = with_text_field(cx, "");
    cx.simulate_input("photos of birds");
    press_key(cx, "alt-backspace");
    assert_eq!(text(&field, cx), "photos of ");
    press_key(cx, "cmd-left alt-right");
    cx.simulate_input("!");
    assert_eq!(text(&field, cx), "photos! of ");
    press_key(cx, "delete backspace");
    assert_eq!(text(&field, cx), "photosof ");
}

#[gpui::test]
fn copying_cuts_pastes_and_joins_the_lines(cx: &mut TestAppContext) {
    let (field, _, cx) = with_text_field(cx, "toucan");
    press_key(cx, "cmd-a cmd-c right cmd-v");
    assert_eq!(text(&field, cx), "toucantoucan");
    press_key(cx, "alt-shift-left cmd-x");
    assert_eq!(text(&field, cx), "");
    cx.write_to_clipboard(ClipboardItem::new_string("one\ntwo".into()));
    press_key(cx, "cmd-v");
    assert_eq!(text(&field, cx), "one two");
}

#[gpui::test]
fn undoes_by_word_and_redoes(cx: &mut TestAppContext) {
    let (field, _, cx) = with_text_field(cx, "");
    cx.simulate_input("pale green");
    press_key(cx, "cmd-z");
    let after_one = text(&field, cx);
    assert!("pale green".starts_with(&after_one) && after_one.len() < 10);
    press_key(cx, "cmd-z cmd-z");
    assert_eq!(text(&field, cx), "");
    press_key(cx, "cmd-shift-z cmd-shift-z cmd-shift-z");
    assert_eq!(text(&field, cx), "pale green");
}

#[gpui::test]
fn mouse_selects_by_dragging_and_two_clicks_take_the_word(cx: &mut TestAppContext) {
    let (field, _, cx) = with_text_field(cx, "pale green");
    let area = place(cx, "field");
    let at_letter = |letter: f32| {
        let x = area.left() + px(8.0 + LETTER_WIDTH * letter);
        point(x, area.center().y)
    };
    cx.simulate_mouse_down(at_letter(0.1), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(at_letter(4.0), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at_letter(4.0), MouseButton::Left, Modifiers::default());
    cx.simulate_input("dark");
    assert_eq!(text(&field, cx), "dark green");
    click_times(cx, "field", 3);
    cx.simulate_input("x");
    assert_eq!(text(&field, cx), "x");
}

#[gpui::test]
fn enter_confirms_and_the_tree_shows_text_and_error(cx: &mut TestAppContext) {
    let (field, events, cx) = with_text_field(cx, "cover");
    press_key(cx, "enter");
    assert_eq!(events.events(), ["confirmed"]);
    cx.update(|_, cx| {
        field.update(cx, |field, cx| {
            field.show_error(Some("A folder with this name already exists".into()), cx);
        });
    });
    let node = tree(cx).node("TextInput", "Name");
    assert_eq!(node.value(), "cover");
    assert_eq!(node.description(), "A folder with this name already exists");
    assert!(node.accepts("SetValue"));
}

#[gpui::test]
fn a_disabled_field_leaves_the_tab_order_and_takes_no_text(cx: &mut TestAppContext) {
    let (field, _, cx) = with_text_field(cx, "fixed");
    cx.update(|_, cx| {
        field.update(cx, |field, cx| field.disable("System folder", cx));
    });
    cx.simulate_input("abc");
    press_key(cx, "backspace");
    assert_eq!(text(&field, cx), "fixed");
    assert!(!tree(cx).node("TextInput", "Name").is_interactive());
}

fn with_search_box(
    cx: &mut TestAppContext,
) -> (Entity<SearchBox>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let search = cx.new(|cx| SearchBox::new("Search the library", cx));
        cx.subscribe(&search, move |_, Searched { text, mode }, _| {
            log.annotate(format!("{mode:?} {text}"));
        })
        .detach();
        search.update(cx, |search, cx| search.focus(window, cx));
        kept = Some(search.clone());
        Box::new(move |_, _| search.clone())
    });
    (kept.expect("the search box was built"), events, cx)
}

#[gpui::test]
fn text_search_replies_to_each_letter_and_esc_clears(cx: &mut TestAppContext) {
    let (_, events, cx) = with_search_box(cx);
    cx.simulate_input("av");
    press_key(cx, "escape");
    assert_eq!(events.events(), ["Text a", "Text av", "Text "]);
}

#[gpui::test]
fn smart_search_waits_for_the_person_to_stop(cx: &mut TestAppContext) {
    let (search, events, cx) = with_search_box(cx);
    cx.update(|window, cx| search.update(cx, |search, cx| search.focus(window, cx)));
    cx.update(|_, cx| assert_eq!(search.read(cx).mode(), SearchBoxMode::Smart));
    cx.simulate_input("beach");
    cx.executor().advance_clock(Duration::from_millis(299));
    cx.run_until_parked();
    assert!(events.events().is_empty());
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(events.events(), ["Smart beach"]);
    assert_eq!(
        tree(cx).node("Button", "Smart search").toggled(),
        Some("True")
    );
}

#[gpui::test]
fn number_goes_up_with_the_arrow_and_respects_the_limits(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = build(cx, |window, cx| {
        let number = cx.new(|cx| NumberField::new("Columns", 4, 1..=20, window, cx));
        cx.subscribe(&number, move |_, NumberChanged(number), _| {
            log.annotate(number.to_string());
        })
        .detach();
        number.focus_handle(cx).focus(window, cx);
        Box::new(move |_, _| div().w(px(80.0)).child(number.clone()))
    });
    press_key(cx, "up shift-up shift-up down");
    assert_eq!(events.events(), ["5", "15", "20", "19"]);
    press_key(cx, "cmd-a");
    cx.simulate_input("abc");
    press_key(cx, "enter");
    assert_eq!(tree(cx).node("NumberInput", "Columns").value(), "19");
}
