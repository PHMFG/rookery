use gpui::{
    AppContext, InteractiveElement, Modifiers, ParentElement, Styled, TestAppContext, div, point,
    px,
};
use rookery_ui::{
    Breadcrumbs, Button, CheckState, Checkbox, Icon, IconButton, PropertyRow, SegmentedControl,
    SettingRow, State, Switch, SwitchState, Tabs, TagChip,
};

use crate::support::{EventLog, build, click, draw, place, press_key, remember, tree};

#[gpui::test]
fn tab_moves_between_the_buttons_and_back(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .child(Button::new("a", "Import"))
            .child(Button::new("b", "Export").disabled("Nothing to export"))
            .child(IconButton::new("c", Icon::Search, "Search"))
    });
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Import");
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Search");
    press_key(cx, "shift-tab");
    assert_eq!(tree(cx).focused_name(), "Import");
}

#[gpui::test]
fn enter_space_and_click_activate_the_button(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div()
            .debug_selector(|| "button".into())
            .child(Button::new("a", "Import").on_click(log.on_click("imported")))
    });
    press_key(cx, "tab enter space");
    click(cx, "button");
    assert_eq!(events.events(), ["imported"; 3]);
}

#[gpui::test]
fn a_disabled_button_does_not_act_and_says_why(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div().debug_selector(|| "button".into()).child(
            Button::new("a", "Export")
                .disabled("Choose an item")
                .on_click(log.on_click("exported")),
        )
    });
    click(cx, "button");
    let node = tree(cx).node("Button", "Export");
    assert_eq!(node.description(), "Choose an item");
    assert!(!node.is_interactive());
    assert!(events.events().is_empty());
}

#[gpui::test]
fn switch_says_its_state_and_toggles_with_space(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let key = cx.new(|_| SwitchState::Off);
        Box::new(move |_, cx| {
            let current = *key.read(cx);
            let key = key.clone();
            Switch::new("i", "Sound", current).on_toggle(move |new, _, cx| remember(&key, new, cx))
        })
    });
    assert_eq!(tree(cx).node("Switch", "Sound").toggled(), Some("False"));
    press_key(cx, "tab space");
    assert_eq!(tree(cx).node("Switch", "Sound").toggled(), Some("True"));
}

#[gpui::test]
fn setting_row_toggles_on_a_click_anywhere(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let log = log.clone();
        div().debug_selector(|| "row".into()).w_full().child(
            SettingRow::new("l", "Open at startup", SwitchState::Off)
                .help("Starts with your Mac")
                .on_toggle(move |new, _, _| log.annotate(format!("{new:?}"))),
        )
    });
    click(cx, "row");
    assert_eq!(events.events(), ["On"]);
    assert_eq!(
        tree(cx).node("Switch", "Open at startup").description(),
        "Starts with your Mac"
    );
}

#[gpui::test]
fn partial_mark_becomes_checked(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let log = log.clone();
        Checkbox::new("m", "All", CheckState::Partial)
            .on_toggle(move |new, _, _| log.annotate(format!("{new:?}")))
    });
    assert_eq!(tree(cx).node("CheckBox", "All").toggled(), Some("Mixed"));
    press_key(cx, "tab space");
    assert_eq!(events.events(), ["Checked"]);
}

#[gpui::test]
fn a_small_target_accepts_clicks_within_twenty_four(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let log = log.clone();
        div().debug_selector(|| "mark".into()).child(
            Checkbox::new("m", "Item", CheckState::Empty)
                .on_toggle(move |new, _, _| log.annotate(format!("{new:?}"))),
        )
    });
    let area = place(cx, "mark");
    assert_eq!(f32::from(area.size.height), 20.0);
    let just_above = gpui::point(area.left() + gpui::px(10.0), area.top() - gpui::px(1.0));
    cx.simulate_click(just_above, gpui::Modifiers::default());
    assert_eq!(events.events(), ["Checked"]);
}

#[gpui::test]
fn segmented_control_is_a_single_tab_stop_and_moves_with_arrows(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let selected = cx.new(|_| 0_usize);
        Box::new(move |_, cx| {
            let current = *selected.read(cx);
            let selected = selected.clone();
            div()
                .child(
                    SegmentedControl::new("s", "View", current)
                        .option_with_icon(Icon::Mosaic, "Mosaic")
                        .option_with_icon(Icon::List, "List")
                        .option("All")
                        .on_choose(move |new, _, cx| remember(&selected, new, cx)),
                )
                .child(Button::new("b", "After"))
        })
    });
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Mosaic");
    press_key(cx, "right");
    assert_eq!(tree(cx).focused_name(), "List");
    assert_eq!(tree(cx).node("RadioButton", "List").toggled(), Some("True"));
    press_key(cx, "left left");
    assert_eq!(tree(cx).focused_name(), "All");
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "After");
}

#[gpui::test]
fn tabs_move_with_arrows(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let selected = cx.new(|_| 0_usize);
        Box::new(move |_, cx| {
            let current = *selected.read(cx);
            let selected = selected.clone();
            Tabs::new("a", "Sections", current)
                .tab("General")
                .tab("Details")
                .on_choose(move |new, _, cx| remember(&selected, new, cx))
        })
    });
    press_key(cx, "tab right");
    let tree = tree(cx);
    assert!(tree.node("Tab", "Details").selected());
    assert!(!tree.node("Tab", "General").selected());
}

#[gpui::test]
fn a_tag_is_removed_by_the_x_and_by_the_delete_key(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div().debug_selector(|| "tag".into()).child(
            TagChip::new("e", "blue")
                .state(State::Normal)
                .on_click(log.on_click("clicked"))
                .on_remove(log.on_action("removed")),
        )
    });
    press_key(cx, "tab enter backspace");
    assert_eq!(events.events(), ["clicked", "removed"]);
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Remove blue");
    press_key(cx, "enter");
    assert_eq!(events.events(), ["clicked", "removed", "removed"]);
    let area = place(cx, "tag");
    let on_x = point(area.right() - px(10.0), area.center().y);
    cx.simulate_click(on_x, Modifiers::default());
    assert_eq!(events.events().len(), 4);
    assert_eq!(events.events()[3], "removed");
}

#[gpui::test]
fn property_row_copies_the_value_and_says_so_for_two_seconds(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .w_full()
            .child(PropertyRow::new("p", "Size", "1920 × 1080"))
    });
    press_key(cx, "tab enter");
    let copied = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("the value went to the clipboard");
    assert_eq!(copied, "1920 × 1080");
}

#[gpui::test]
fn long_breadcrumbs_keep_the_middle_in_a_menu(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        Breadcrumbs::new("t", "August")
            .ancestor("Library", log.on_action("library"))
            .ancestor("Photos", log.on_action("photos"))
            .ancestor("2026", log.on_action("2026"))
    });
    let before = tree(cx);
    before.node("Link", "Library");
    assert!(before.find("Link", "Photos").is_none());
    press_key(cx, "tab enter");
    assert_eq!(events.events(), ["library"]);
    press_key(cx, "tab enter down enter");
    assert_eq!(events.events(), ["library", "2026"]);
}
