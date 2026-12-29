use gpui::{
    AppContext, Bounds, Entity, Focusable, InteractiveElement, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, ParentElement, Pixels, Point, Styled, TestAppContext,
    VisualTestContext, div, point, px, size,
};
use rookery_ui::{
    Button, Dialog, DialogAnswer, SuggestField, SuggestFieldEvent, Suggestion, SuggestionQuery,
};

use crate::support::{EventLog, Tree, build, place, press_key, tree};

type Subjects = SuggestField<u32>;

const WIDTH: f32 = 240.0;
const ROW_HEIGHT: f32 = 28.0;
const THREE: [(u32, &str); 3] = [(1, "garden"), (2, "garlic"), (3, "gate")];

struct Scene {
    field: Entity<Subjects>,
    requests: Entity<Vec<SuggestionQuery>>,
    log: EventLog,
}

impl Scene {
    fn build(cx: &mut TestAppContext) -> (Self, &mut VisualTestContext) {
        Self::at(cx, 0.0)
    }

    fn at(cx: &mut TestAppContext, descent: f32) -> (Self, &mut VisualTestContext) {
        let (log, mut scene) = (EventLog::default(), None);
        let cx = build(cx, |window, cx| {
            let field = cx.new(|cx| Subjects::new("Subject", window, cx));
            let requests = cx.new(|_| Vec::new());
            let (events, arrived) = (log.clone(), requests.clone());
            cx.subscribe(&field, move |_, event, cx| match event {
                SuggestFieldEvent::Changed(request) => {
                    arrived.update(cx, |requests, _| requests.push(request.clone()));
                }
                SuggestFieldEvent::Chosen(key) => events.annotate(format!("chose {key}")),
                SuggestFieldEvent::Confirmed(text) => events.annotate(format!("created {text}")),
            })
            .detach();
            field.focus_handle(cx).focus(window, cx);
            scene = Some(Self {
                field: field.clone(),
                requests,
                log: log.clone(),
            });
            Box::new(move |_, _| {
                div()
                    .w(px(WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(400.0))
                    .child(
                        div()
                            .mt(px(descent))
                            .debug_selector(|| "field".into())
                            .child(field.clone()),
                    )
                    .child(
                        div()
                            .debug_selector(|| "other".into())
                            .child(Button::new("other", "Other").on_click(log.on_click("other"))),
                    )
            })
        });
        (scene.expect("the scene was built"), cx)
    }

    fn request(&self, cx: &mut VisualTestContext) -> SuggestionQuery {
        cx.update(|_, cx| self.requests.read(cx).last().cloned())
            .expect("the field asked for options")
    }

    fn respond(
        &self,
        request: &SuggestionQuery,
        options: &[(u32, &'static str)],
        cx: &mut VisualTestContext,
    ) {
        let options = options
            .iter()
            .map(|(key, name)| Suggestion::new(*key, *name));
        self.field
            .update(cx, |field, cx| field.suggest(request, options, cx));
        cx.run_until_parked();
    }

    fn write(&self, text: &str, options: &[(u32, &'static str)], cx: &mut VisualTestContext) {
        cx.simulate_input(text);
        let request = self.request(cx);
        self.respond(&request, options, cx);
    }

    fn text(&self, cx: &mut VisualTestContext) -> String {
        cx.update(|_, cx| self.field.read(cx).text(cx).to_owned())
    }

    fn has_focus(&self, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| self.field.focus_handle(cx).is_focused(window))
    }
}

fn announced_options(tree: &Tree) -> Vec<String> {
    let mut options: Vec<_> = tree
        .nodes()
        .into_iter()
        .filter(|node| node.role() == "ListBoxOption")
        .map(|node| (node.position_in_list(), node.name().to_owned()))
        .collect();
    options.sort();
    options.into_iter().map(|(_, name)| name).collect()
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    let tree = tree(cx);
    let is_open = tree.node("EditableComboBox", "Subject").expanded() == Some(true);
    assert_eq!(is_open, tree.find("ListBox", "Subject").is_some());
    is_open
}

fn row(index: usize, cx: &mut VisualTestContext) -> Point<Pixels> {
    let field: Bounds<Pixels> = place(cx, "field");
    field.bottom_left() + point(px(40.0), px(9.0 + ROW_HEIGHT * (index as f32 + 0.5)))
}

fn move_to(point: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(point, None, Modifiers::default());
}

fn hold_enter(cx: &mut VisualTestContext) {
    let keystroke = Keystroke::parse("enter").expect("a known key");
    for is_held in [false, true, true] {
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held,
            prefer_character_input: false,
        });
    }
    cx.simulate_event(KeyUpEvent { keystroke });
}

#[gpui::test]
fn arrows_and_enter_choose_without_focus_leaving_the_text(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    assert_eq!(scene.request(cx).text(), "ga");
    assert_eq!(tree(cx).focused_name(), "Subject");
    press_key(cx, "down down");
    assert_eq!(tree(cx).focused_name(), "garlic");
    assert!(scene.has_focus(cx));
    press_key(cx, "enter");
    assert_eq!(scene.log.events(), ["chose 2"]);
    assert_eq!(scene.text(cx), "garlic");
    assert!(!is_open(cx) && scene.has_focus(cx));
}

#[gpui::test]
fn nothing_starts_highlighted_and_enter_confirms_what_was_typed(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let still = row(0, cx);
    move_to(still, cx);
    scene.write("r", &THREE, cx);
    press_key(cx, "enter");
    assert_eq!(scene.log.events(), ["created gar"]);
    assert!(!is_open(cx));
}

#[gpui::test]
fn new_letter_removes_the_highlight(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    press_key(cx, "down");
    cx.simulate_input("r");
    press_key(cx, "enter");
    assert_eq!(scene.log.events(), ["created gar"]);
}

#[gpui::test]
fn late_reply_is_refused(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    cx.simulate_input("ga");
    let old = scene.request(cx);
    cx.simulate_input("r");
    scene.respond(&old, &THREE, cx);
    assert!(!is_open(cx));
    let current = scene.request(cx);
    scene.respond(&current, &THREE[2..], cx);
    scene.respond(&old, &THREE, cx);
    assert_eq!(announced_options(&tree(cx)), ["gate"]);
}

#[gpui::test]
fn after_closing_only_the_next_letter_opens(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let request = scene.request(cx);
    press_key(cx, "escape");
    scene.respond(&request, &THREE, cx);
    assert!(!is_open(cx));
    scene.write("r", &THREE, cx);
    assert!(is_open(cx));
    let request = scene.request(cx);
    press_key(cx, "down enter");
    scene.respond(&request, &THREE, cx);
    assert!(!is_open(cx));
}

#[gpui::test]
fn the_highlight_follows_the_option_and_leaves_with_it(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let request = scene.request(cx);
    press_key(cx, "down down");
    scene.respond(&request, &[(9, "gala"), (1, "garden"), (2, "garlic")], cx);
    assert_eq!(tree(cx).focused_name(), "garlic");
    scene.respond(&request, &THREE[..1], cx);
    assert_eq!(tree(cx).focused_name(), "Subject");
    press_key(cx, "enter");
    assert!(scene.log.events().is_empty());
    press_key(cx, "enter");
    assert_eq!(scene.log.events(), ["created ga"]);
}

#[gpui::test]
fn list_emptied_while_highlighted_does_not_create_a_text_on_enter(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let request = scene.request(cx);
    press_key(cx, "down");
    scene.respond(&request, &[], cx);
    assert!(!is_open(cx));
    press_key(cx, "enter");
    assert!(scene.log.events().is_empty());
}

#[gpui::test]
fn a_held_enter_selects_only_once(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    press_key(cx, "down");
    hold_enter(cx);
    assert_eq!(scene.log.events(), ["chose 1"]);
}

#[gpui::test]
fn a_held_enter_confirms_the_text_only_once(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    cx.simulate_input("ga");
    hold_enter(cx);
    assert_eq!(scene.log.events(), ["created ga"]);
    press_key(cx, "enter");
    assert_eq!(scene.log.events().len(), 2);
}

#[gpui::test]
fn clicking_selects_without_taking_focus(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let second = row(1, cx);
    cx.simulate_click(second, Modifiers::default());
    assert_eq!(scene.log.events(), ["chose 2"]);
    assert!(scene.has_focus(cx));
}

#[gpui::test]
fn releasing_the_mouse_on_another_option_does_not_choose(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let (request, first) = (scene.request(cx), row(0, cx));
    cx.simulate_mouse_down(first, MouseButton::Left, Modifiers::default());
    scene.respond(&request, &THREE[1..], cx);
    cx.simulate_mouse_up(first, MouseButton::Left, Modifiers::default());
    assert!(scene.log.events().is_empty());
    assert!(is_open(cx));
}

#[gpui::test]
fn clicking_outside_closes_the_list_and_counts_where_it_landed(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let other = place(cx, "other").center();
    cx.simulate_click(other, Modifiers::default());
    assert_eq!(scene.log.events(), ["other"]);
    assert!(!is_open(cx));
}

#[gpui::test]
fn clicking_empty_space_closes_the_list_and_focus_stays(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    let empty = place(cx, "field").top_right() + point(px(200.0), px(0.0));
    cx.simulate_click(empty, Modifiers::default());
    assert!(!is_open(cx) && scene.has_focus(cx));
}

#[gpui::test]
fn tab_closes_the_list_and_goes_to_the_next_control(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    press_key(cx, "down tab");
    assert_eq!(tree(cx).focused_name(), "Other");
    press_key(cx, "shift-tab");
    let request = scene.request(cx);
    scene.respond(&request, &THREE, cx);
    assert!(!is_open(cx));
    assert!(scene.log.events().is_empty());
}

#[gpui::test]
fn with_the_list_closed_the_arrows_move_in_the_text(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    cx.simulate_input("ga");
    press_key(cx, "up");
    cx.simulate_input("a");
    press_key(cx, "down");
    cx.simulate_input("z");
    assert_eq!(scene.text(cx), "agaz");
}

#[gpui::test]
fn setting_the_text_from_the_app_does_not_request_options(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    scene.field.update(cx, |field, cx| field.set_text("", cx));
    assert!(!is_open(cx));
    assert_eq!(cx.update(|_, cx| scene.requests.read(cx).len()), 2);
}

fn in_a_dialog(cx: &mut TestAppContext) -> (Entity<Subjects>, EventLog, &mut VisualTestContext) {
    let (events, mut kept) = (EventLog::default(), None);
    let log = events.clone();
    let cx = build(cx, |window, cx| {
        let field = cx.new(|cx| Subjects::new("Subject", window, cx));
        let dialog = cx.new(|cx| {
            Dialog::new("Merge?", "The two become one.", "Merge", cx)
                .content(field.clone(), Some(field.focus_handle(cx)))
        });
        cx.subscribe(&field, |field, event, cx| {
            if let SuggestFieldEvent::Changed(request) = event {
                field.update(cx, |field, cx| {
                    field.suggest(
                        request,
                        THREE.map(|(key, name)| Suggestion::new(key, name)),
                        cx,
                    );
                });
            }
        })
        .detach();
        cx.subscribe(&dialog, move |_, feedback: &DialogAnswer, _| {
            log.annotate(format!("{feedback:?}"));
        })
        .detach();
        dialog.update(cx, |dialog, cx| dialog.open(window, cx));
        kept = Some(field);
        Box::new(move |_, _| div().child(dialog.clone()))
    });
    cx.run_until_parked();
    (kept.expect("the dialog was built"), events, cx)
}

#[gpui::test]
fn esc_and_enter_from_the_list_do_not_reach_the_dialog(cx: &mut TestAppContext) {
    let (field, events, cx) = in_a_dialog(cx);
    cx.simulate_input("ga");
    press_key(cx, "escape");
    assert!(events.events().is_empty());
    cx.simulate_input("n");
    press_key(cx, "down enter");
    assert!(events.events().is_empty());
    assert_eq!(
        cx.update(|_, cx| field.read(cx).text(cx).to_owned()),
        "garden"
    );
    press_key(cx, "escape");
    assert_eq!(events.events(), ["Canceled"]);
}

#[gpui::test]
fn the_second_enter_after_choosing_confirms_the_dialog(cx: &mut TestAppContext) {
    let (_, events, cx) = in_a_dialog(cx);
    cx.simulate_input("ga");
    press_key(cx, "down");
    press_key(cx, "enter");
    assert!(events.events().is_empty());
    press_key(cx, "enter");
    assert_eq!(events.events(), ["Confirmed"]);
}

#[gpui::test]
fn screen_reader_hears_a_single_list_with_the_count_and_the_position(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    cx.simulate_input("ga");
    assert_eq!(
        tree(cx).node("EditableComboBox", "Subject").expanded(),
        Some(false)
    );
    let request = scene.request(cx);
    let options = [
        Suggestion::new(1, "garden").number(12),
        Suggestion::new(2, "garlic"),
    ];
    scene
        .field
        .update(cx, |field, cx| field.suggest(&request, options, cx));
    press_key(cx, "down");
    let tree = tree(cx);
    let count_role = |role| {
        tree.nodes()
            .iter()
            .filter(|node| node.role() == role)
            .count()
    };
    assert_eq!((count_role("ListBox"), count_role("ListBoxOption")), (1, 2));
    assert_eq!(
        tree.node("EditableComboBox", "Subject").description(),
        "2 suggestions"
    );
    assert_eq!(tree.node("Status", "").value(), "2 suggestions");
    assert_eq!(tree.focused().description(), "12, option 1 of 2");
    assert_eq!(
        tree.node("ListBoxOption", "garlic").description(),
        "option 2 of 2"
    );
}

fn many(cx: &mut VisualTestContext, scene: &Scene) {
    cx.simulate_input("a");
    let request = scene.request(cx);
    let options = (1..=100).map(|key| Suggestion::new(key, format!("subject {key}")));
    scene
        .field
        .update(cx, |field, cx| field.suggest(&request, options, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn long_list_shows_eight_and_scrolls_to_the_highlighted_option(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    many(cx, &scene);
    assert_eq!(announced_options(&tree(cx)).len(), 8);
    let has_no_scroll_bar = |cx| {
        tree(cx)
            .nodes()
            .iter()
            .all(|node| node.role() != "ScrollBar")
    };
    assert!(has_no_scroll_bar(cx));
    let (eighth, ninth) = (row(7, cx), row(8, cx));
    press_key(cx, "up");
    assert_eq!(tree(cx).focused_name(), "subject 100");
    assert_eq!(announced_options(&tree(cx))[0], "subject 93");
    cx.simulate_click(eighth, Modifiers::default());
    assert_eq!(scene.log.events(), ["chose 100"]);
    many(cx, &scene);
    press_key(cx, "up");
    many(cx, &scene);
    assert_eq!(announced_options(&tree(cx))[0], "subject 1");
    cx.simulate_click(ninth, Modifiers::default());
    assert_eq!(scene.log.events(), ["chose 100"]);
}

#[gpui::test]
fn without_room_below_the_list_opens_above(cx: &mut TestAppContext) {
    let (_, screen) = Scene::build(cx);
    let height = screen.update(|window, _| window.viewport_size().height);
    let (scene, cx) = Scene::at(cx, f32::from(height) - 100.0);
    scene.write("ga", &THREE, cx);
    let top = place(cx, "field").origin;
    let last = top + point(px(40.0), px(-9.0 - ROW_HEIGHT / 2.0));
    cx.simulate_click(last, Modifiers::default());
    assert_eq!(scene.log.events(), ["chose 3"]);
}

#[gpui::test]
fn in_a_short_window_a_click_on_the_field_never_picks_an_option(cx: &mut TestAppContext) {
    for height in [480.0, 320.0, 240.0] {
        for descent in [0.0, height / 3.0, height / 2.0, height - 80.0] {
            for part in [0.1, 0.5, 0.9] {
                let (scene, cx) = Scene::at(cx, descent);
                cx.simulate_resize(size(px(800.0), px(height)));
                many(cx, &scene);
                assert!(!announced_options(&tree(cx)).is_empty());
                let field = place(cx, "field");
                let spot = point(field.center().x, field.top() + field.size.height * part);
                cx.simulate_click(spot, Modifiers::default());
                assert_eq!(
                    scene.log.events(),
                    Vec::<String>::new(),
                    "{height} {descent}"
                );
            }
        }
    }
}

#[gpui::test]
fn enter_after_choosing_does_not_report_a_new_text(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    press_key(cx, "down");
    press_key(cx, "enter");
    press_key(cx, "enter");
    assert_eq!(scene.log.events(), ["chose 1"]);
    assert!(scene.has_focus(cx));
}

#[gpui::test]
fn text_edited_after_choosing_is_new_again(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    press_key(cx, "down");
    press_key(cx, "enter");
    let chosen = scene.text(cx);
    cx.simulate_input("x");
    press_key(cx, "backspace");
    press_key(cx, "enter");
    let created = format!("created {chosen}");
    assert_eq!(scene.log.events(), ["chose 1", created.as_str()]);
}

#[gpui::test]
fn text_the_app_writes_after_the_choice_is_new(cx: &mut TestAppContext) {
    let (scene, cx) = Scene::build(cx);
    scene.write("ga", &THREE, cx);
    press_key(cx, "down");
    press_key(cx, "enter");
    scene
        .field
        .update(cx, |field, cx| field.set_text("river", cx));
    press_key(cx, "enter");
    assert_eq!(scene.log.events(), ["chose 1", "created river"]);
}
