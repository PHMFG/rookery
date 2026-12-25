use std::time::Duration;

use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, Modifiers, ParentElement, Styled,
    TestAppContext, VisualTestContext, div, point, px,
};
use rookery_ui::{
    Button, Chosen, Dialog, DialogAnswer, Intent, MenuAnchor, MenuCommand, MenuEntry, Notice,
    Notices, PopupMenu, Select, TextField,
};

use crate::support::{
    EventLog, build, build_without_reader, click, last_frame_tree, press_key, requested_frames,
    tree,
};

fn entries(log: &EventLog) -> Vec<MenuEntry> {
    vec![
        MenuCommand::new("Open")
            .shortcut("↩")
            .on_choose(log.on_action("opened"))
            .into(),
        MenuCommand::new("Export")
            .disabled("Choose an item")
            .on_choose(log.on_action("exported"))
            .into(),
        MenuCommand::new("Move to")
            .submenu([
                MenuCommand::new("Inbox")
                    .on_choose(log.on_action("moved to Inbox"))
                    .into(),
                MenuCommand::new("Archive")
                    .on_choose(log.on_action("moved to Archive"))
                    .into(),
            ])
            .into(),
        MenuEntry::Divider,
        MenuCommand::new("Delete")
            .intent(Intent::Destructive)
            .on_choose(log.on_action("deleted"))
            .into(),
    ]
}

fn with_popup_menu(
    cx: &mut TestAppContext,
) -> (Entity<PopupMenu>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let mut kept = None;
    let items = entries(&log);
    let cx = build(cx, |_, cx| {
        let menu = cx.new(|cx| PopupMenu::new("Actions", items, cx));
        kept = Some(menu.clone());
        Box::new(move |_, _| {
            let trigger = div()
                .debug_selector(|| "trigger".into())
                .child(Button::new("g", "Item actions").on_click(PopupMenu::toggler(&menu)));
            MenuAnchor::new(trigger, &menu)
        })
    });
    (kept.expect("the menu was built"), log, cx)
}

fn is_open(menu: &Entity<PopupMenu>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| menu.read(cx).is_open())
}

#[gpui::test]
fn menu_opens_on_the_first_item_from_the_keyboard_and_returns_focus(cx: &mut TestAppContext) {
    let (menu, _, cx) = with_popup_menu(cx);
    press_key(cx, "tab enter");
    assert_eq!(tree(cx).focused_name(), "Open");
    press_key(cx, "escape");
    assert!(!is_open(&menu, cx));
    assert_eq!(tree(cx).focused_name(), "Item actions");
}

#[gpui::test]
fn arrows_skip_the_disabled_one_and_the_divider_and_enter_chooses(cx: &mut TestAppContext) {
    let (menu, log, cx) = with_popup_menu(cx);
    press_key(cx, "tab enter down");
    assert_eq!(tree(cx).focused_name(), "Move to");
    press_key(cx, "down");
    assert_eq!(tree(cx).focused_name(), "Delete");
    press_key(cx, "down");
    assert_eq!(tree(cx).focused_name(), "Open");
    press_key(cx, "up enter");
    assert_eq!(log.events(), ["deleted"]);
    assert!(!is_open(&menu, cx));
}

#[gpui::test]
fn letter_jumps_to_the_item_and_the_ends_respond_to_home_and_end(cx: &mut TestAppContext) {
    let (_, _, cx) = with_popup_menu(cx);
    press_key(cx, "tab enter m");
    assert_eq!(tree(cx).focused_name(), "Move to");
    press_key(cx, "end");
    assert_eq!(tree(cx).focused_name(), "Delete");
    press_key(cx, "home");
    assert_eq!(tree(cx).focused_name(), "Open");
}

#[gpui::test]
fn submenu_opens_to_the_right_and_esc_closes_one_at_a_time(cx: &mut TestAppContext) {
    let (menu, log, cx) = with_popup_menu(cx);
    press_key(cx, "tab enter down right");
    assert_eq!(tree(cx).focused_name(), "Inbox");
    assert_eq!(tree(cx).node("MenuItem", "Move to").expanded(), Some(true));
    press_key(cx, "escape");
    assert!(is_open(&menu, cx));
    assert_eq!(tree(cx).focused_name(), "Move to");
    press_key(cx, "right down enter");
    assert_eq!(log.events(), ["moved to Archive"]);
    assert!(!is_open(&menu, cx));
}

#[gpui::test]
fn clicking_outside_closes_the_menu_without_triggering_what_is_under_it(cx: &mut TestAppContext) {
    let (menu, log, cx) = with_popup_menu(cx);
    click(cx, "trigger");
    assert!(is_open(&menu, cx));
    click(cx, "trigger");
    assert!(!is_open(&menu, cx));
    assert!(log.events().is_empty());
}

#[gpui::test]
fn context_menu_opens_at_the_point_and_a_click_chooses(cx: &mut TestAppContext) {
    let (menu, log, cx) = with_popup_menu(cx);
    let spot = point(px(200.0), px(200.0));
    cx.update(|window, cx| {
        menu.update(cx, |menu, cx| menu.open_at(spot, window, cx));
    });
    cx.run_until_parked();
    cx.simulate_click(spot + point(px(20.0), px(15.0)), Modifiers::default());
    assert_eq!(log.events(), ["opened"]);
}

#[gpui::test]
fn disabled_menu_item_does_not_act_on_click(cx: &mut TestAppContext) {
    let (menu, log, cx) = with_popup_menu(cx);
    let spot = point(px(200.0), px(200.0));
    cx.update(|window, cx| {
        menu.update(cx, |menu, cx| menu.open_at(spot, window, cx));
    });
    cx.run_until_parked();
    cx.simulate_click(spot + point(px(20.0), px(45.0)), Modifiers::default());
    assert!(is_open(&menu, cx));
    assert!(log.events().is_empty());
}

#[gpui::test]
fn select_opens_on_the_chosen_one_and_confirms_with_enter(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = build(cx, |_, cx| {
        let select = cx.new(|cx| Select::new("Sort", ["Name", "Date", "Size"], cx));
        select.update(cx, |select, cx| select.choose(Some(1), cx));
        cx.subscribe(&select, move |_, Chosen(index), _| {
            log.annotate(index.to_string());
        })
        .detach();
        Box::new(move |_, _| div().w(px(200.0)).child(select.clone()))
    });
    assert_eq!(tree(cx).node("ComboBox", "Sort").value(), "Date");
    press_key(cx, "tab down");
    assert_eq!(tree(cx).focused_name(), "Date");
    press_key(cx, "down enter");
    assert_eq!(events.events(), ["2"]);
    let after = tree(cx);
    assert_eq!(after.focused_name(), "Sort");
    assert_eq!(after.node("ComboBox", "Sort").value(), "Size");
    press_key(cx, "enter up escape");
    assert_eq!(events.events(), ["2"]);
}

fn with_dialog(
    cx: &mut TestAppContext,
    intent: Intent,
) -> (Entity<Dialog>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let field = cx.new(|cx| TextField::new("Folder name", cx));
        let first = field.focus_handle(cx);
        let dialog = cx.new(|cx| {
            Dialog::new(
                "Create the folder?",
                "It stays in the library.",
                "Create",
                cx,
            )
            .intent(intent)
            .content(field, Some(first))
        });
        cx.subscribe(&dialog, move |_, feedback: &DialogAnswer, _| {
            log.annotate(format!("{feedback:?}"));
        })
        .detach();
        kept = Some(dialog.clone());
        Box::new(move |_, _| {
            let open = dialog.clone();
            div()
                .child(
                    Button::new("new", "New folder").on_click(move |_, window, cx| {
                        open.update(cx, |dialog, cx| dialog.open(window, cx));
                    }),
                )
                .child(Button::new("other", "Other"))
                .child(dialog.clone())
        })
    });
    (kept.expect("the dialog was built"), events, cx)
}

#[gpui::test]
fn the_dialog_traps_focus_in_both_directions(cx: &mut TestAppContext) {
    let (_, _, cx) = with_dialog(cx, Intent::Normal);
    press_key(cx, "tab enter");
    let mut names = vec![tree(cx).focused_name()];
    for _ in 0..3 {
        press_key(cx, "tab");
        names.push(tree(cx).focused_name());
    }
    assert_eq!(names, ["Folder name", "Cancel", "Create", "Folder name"]);
    press_key(cx, "shift-tab");
    assert_eq!(tree(cx).focused_name(), "Create");
}

#[gpui::test]
fn enter_in_the_field_confirms_and_focus_returns_to_the_button(cx: &mut TestAppContext) {
    let (dialog, events, cx) = with_dialog(cx, Intent::Normal);
    press_key(cx, "tab enter");
    cx.simulate_input("Birds");
    press_key(cx, "enter");
    assert_eq!(events.events(), ["Confirmed"]);
    assert!(!cx.update(|_, cx| dialog.read(cx).is_open()));
    assert_eq!(tree(cx).focused_name(), "New folder");
}

#[gpui::test]
fn esc_cancels_and_enter_on_cancel_does_not_confirm(cx: &mut TestAppContext) {
    let (_, events, cx) = with_dialog(cx, Intent::Normal);
    press_key(cx, "tab enter escape");
    press_key(cx, "enter tab enter");
    assert_eq!(events.events(), ["Canceled", "Canceled"]);
}

#[gpui::test]
fn a_dialog_that_deletes_starts_on_cancel_and_enter_in_the_field_does_not_delete(
    cx: &mut TestAppContext,
) {
    let (dialog, events, cx) = with_dialog(cx, Intent::Destructive);
    press_key(cx, "tab enter");
    assert_eq!(tree(cx).focused_name(), "Cancel");
    press_key(cx, "shift-tab enter");
    assert!(events.events().is_empty());
    assert!(cx.update(|_, cx| dialog.read(cx).is_open()));
}

fn with_notices(cx: &mut TestAppContext) -> (Entity<Notices>, &mut VisualTestContext) {
    let (notices, cx) = with_notices_without_reader(cx);
    cx.simulate_accessibility_activation();
    (notices, cx)
}

fn with_notices_without_reader(
    cx: &mut TestAppContext,
) -> (Entity<Notices>, &mut VisualTestContext) {
    let mut kept = None;
    let cx = build_without_reader(cx, |_, cx| {
        let notices = cx.new(Notices::new);
        kept = Some(notices.clone());
        Box::new(move |_, _| div().size_full().child(notices.clone()))
    });
    (kept.expect("the notices were built"), cx)
}

fn show(notices: &Entity<Notices>, notice: Notice, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        notices.update(cx, |notices, cx| notices.show(notice, window, cx));
    });
}

fn advance(seconds: u64, cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_secs(seconds));
    cx.run_until_parked();
}

#[gpui::test]
fn a_notice_with_undo_stays_ten_seconds(cx: &mut TestAppContext) {
    let (notices, cx) = with_notices(cx);
    let log = EventLog::default();
    let notice = Notice::new("3 items in Trash").offer("Undo", log.on_action("undid"));
    show(&notices, notice.clone(), cx);
    advance(9, cx);
    tree(cx).node("Status", "3 items in Trash");
    advance(1, cx);
    assert!(!cx.update(|_, cx| notices.read(cx).is_open()));
    show(&notices, notice, cx);
    press_key(cx, "tab enter");
    assert_eq!(log.events(), ["undid"]);
    assert!(!cx.update(|_, cx| notices.read(cx).is_open()));
}

#[gpui::test]
fn a_notice_stays_while_the_mouse_is_over_it_or_focus_is_inside(cx: &mut TestAppContext) {
    let (notices, cx) = with_notices(cx);
    let log = EventLog::default();
    show(
        &notices,
        Notice::new("Item deleted").offer("Undo", log.on_action("undid")),
        cx,
    );
    press_key(cx, "tab");
    advance(60, cx);
    assert!(cx.update(|_, cx| notices.read(cx).is_open()));
    let screen = cx.update(|window, _| window.viewport_size());
    let hovered = point(screen.width / 2.0, screen.height - px(70.0));
    cx.update(|window, cx| window.blur(cx));
    cx.simulate_mouse_move(hovered, None, Modifiers::default());
    advance(60, cx);
    assert!(cx.update(|_, cx| notices.read(cx).is_open()));
    cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::default());
    advance(10, cx);
    assert!(!cx.update(|_, cx| notices.read(cx).is_open()));
}

#[gpui::test]
fn progress_stays_until_the_app_replaces_it_and_an_error_uses_the_alert_role(
    cx: &mut TestAppContext,
) {
    let (notices, cx) = with_notices(cx);
    show(&notices, Notice::progress("Importing", 0.5), cx);
    advance(600, cx);
    tree(cx).node("ProgressIndicator", "Importing");
    show(&notices, Notice::error("The disk is full"), cx);
    tree(cx).node("Alert", "The disk is full");
}

fn spoken_when_shown(
    notices: &Entity<Notices>,
    notice: Notice,
    role: &str,
    phrase: &str,
    cx: &mut VisualTestContext,
) -> String {
    show(notices, notice, cx);
    let spoken = last_frame_tree(cx).node(role, phrase).value().to_owned();
    requested_frames(cx);
    assert_eq!(requested_frames(cx), 0, "the still notice asks for frames");
    let after = last_frame_tree(cx).node(role, phrase);
    assert_eq!(after.value(), "", "the phrase stayed to be read again");
    spoken
}

#[gpui::test]
fn screen_reader_says_each_notice_once(cx: &mut TestAppContext) {
    let (notices, cx) = with_notices(cx);
    for _ in 0..2 {
        let notice = Notice::new("Item deleted").offer("Undo", |_, _| {});
        let spoken = spoken_when_shown(&notices, notice, "Status", "Item deleted", cx);
        assert_eq!(spoken, "Item deleted. Undo");
    }
    let error = Notice::error("The disk is full.");
    let spoken = spoken_when_shown(&notices, error, "Alert", "The disk is full.", cx);
    assert_eq!(spoken, "The disk is full.");
}

#[gpui::test]
fn screen_reader_says_only_the_start_and_the_end_of_the_progress(cx: &mut TestAppContext) {
    let (notices, cx) = with_notices(cx);
    let step = |phrase: &'static str, fraction| Notice::progress(phrase, fraction);
    let mut spoken = Vec::new();
    for (phrase, notice) in [
        ("Adding 1 of 3", step("Adding 1 of 3", 0.3)),
        ("Adding 2 of 3", step("Adding 2 of 3", 0.6)),
        ("3 added", Notice::new("3 added")),
        ("Adding 1 of 2", step("Adding 1 of 2", 0.5)),
    ] {
        spoken.push(spoken_when_shown(&notices, notice, "Status", phrase, cx));
    }
    assert_eq!(spoken, ["Adding 1 of 3", "", "3 added", "Adding 1 of 2"]);
}

#[gpui::test]
fn progress_moving_before_the_first_frame_is_still_announced(cx: &mut TestAppContext) {
    let (notices, cx) = with_notices(cx);
    cx.update(|window, cx| {
        notices.update(cx, |notices, cx| {
            notices.show(Notice::progress("Adding 1 of 3", 0.3), window, cx);
            notices.show(Notice::progress("Adding 2 of 3", 0.6), window, cx);
        });
    });
    let tree = last_frame_tree(cx);
    assert_eq!(
        tree.node("Status", "Adding 2 of 3").value(),
        "Adding 2 of 3"
    );
}

#[gpui::test]
fn without_a_screen_reader_the_notice_requests_no_extra_frame(cx: &mut TestAppContext) {
    let (notices, cx) = with_notices_without_reader(cx);
    show(&notices, Notice::new("Item deleted"), cx);
    assert_eq!(requested_frames(cx), 0);
}
