use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, Styled, TestAppContext, VisualTestContext, Window, div, px,
};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::Motion;
use serde_json::Value;

type Drawing = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Stage {
    drawing: Drawing,
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.0))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.0))
            .child((self.drawing)(window, cx))
    }
}

pub fn build<E: IntoElement + 'static>(
    cx: &mut TestAppContext,
    prepare: impl FnOnce(&mut Window, &mut App) -> Box<dyn Fn(&mut Window, &mut App) -> E>,
) -> &mut VisualTestContext {
    let cx = build_without_reader(cx, prepare);
    cx.simulate_accessibility_activation();
    cx
}

pub fn build_without_reader<E: IntoElement + 'static>(
    cx: &mut TestAppContext,
    prepare: impl FnOnce(&mut Window, &mut App) -> Box<dyn Fn(&mut Window, &mut App) -> E>,
) -> &mut VisualTestContext {
    cx.update(|cx| {
        rookery_ui::init(cx, Brand::NEUTRAL, ColorMode::Light)
            .expect("the fonts come with the package");
        rookery_ui::set_motion(cx, Motion::Reduced);
    });
    let (_, cx) = cx.add_window_view(|window, cx| {
        let draw = prepare(window, cx);
        Stage {
            drawing: Box::new(move |window, cx| draw(window, cx).into_any_element()),
        }
    });
    cx.update(|window, _| window.activate_window());
    cx
}

pub fn with_motion(cx: &mut VisualTestContext) {
    cx.update(|_, cx| rookery_ui::set_motion(cx, Motion::Full));
    cx.run_until_parked();
}

pub fn requested_frames(cx: &mut VisualTestContext) -> usize {
    let requests = cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    requests
}

pub fn advance(cx: &mut VisualTestContext, time: Duration) {
    let frame = Duration::from_millis(8);
    let mut elapsed = Duration::ZERO;
    while elapsed < time {
        cx.executor().advance_clock(frame);
        elapsed += frame;
        requested_frames(cx);
    }
}

pub fn draw<E: IntoElement + 'static>(
    cx: &mut TestAppContext,
    drawing: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> &mut VisualTestContext {
    build(cx, |_, _| Box::new(drawing))
}

pub fn remember<T: 'static>(kept: &Entity<T>, value: T, cx: &mut App) {
    kept.update(cx, |kept, _| *kept = value);
    cx.refresh_windows();
}

#[derive(Clone, Default)]
pub struct EventLog(Rc<RefCell<Vec<String>>>);

impl EventLog {
    pub fn annotate(&self, event: impl Into<String>) {
        self.0.borrow_mut().push(event.into());
    }

    pub fn events(&self) -> Vec<String> {
        self.0.borrow().clone()
    }

    pub fn on_click(
        &self,
        event: &'static str,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let log = self.clone();
        move |_, _, _| log.annotate(event)
    }

    pub fn on_action(&self, event: &'static str) -> impl Fn(&mut Window, &mut App) + 'static {
        let log = self.clone();
        move |_, _| log.annotate(event)
    }
}

pub fn press_key(cx: &mut VisualTestContext, keys: &'static str) {
    for key in keys.split(' ') {
        let keystroke = Keystroke::parse(key).expect("a known key");
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

pub fn hold_key(cx: &mut VisualTestContext, key: &'static str, times: usize) {
    let keystroke = Keystroke::parse(key).expect("a known key");
    for turn in 0..times {
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: turn > 0,
            prefer_character_input: false,
        });
    }
    cx.simulate_event(KeyUpEvent { keystroke });
}

pub fn place(cx: &mut VisualTestContext, mark: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(mark)
        .expect("the marked component is on screen")
}

pub fn click(cx: &mut VisualTestContext, mark: &'static str) {
    let point = place(cx, mark).center();
    cx.simulate_click(point, Modifiers::default());
}

pub fn click_times(cx: &mut VisualTestContext, mark: &'static str, times: usize) {
    let point = place(cx, mark).center();
    click_at(cx, point, times);
}

pub fn click_at(cx: &mut VisualTestContext, position: Point<Pixels>, times: usize) {
    (1..=times).for_each(|turn| click_once(cx, position, turn));
}

pub fn click_once(cx: &mut VisualTestContext, position: Point<Pixels>, click_count: usize) {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count,
    });
}

#[derive(Clone, Debug)]
pub struct Node {
    key: String,
    data: Value,
}

impl Node {
    fn aria(&self, field: &str) -> &Value {
        &self.data["aria"][field]
    }

    pub fn role(&self) -> &str {
        self.aria("role").as_str().unwrap_or_default()
    }

    pub fn name(&self) -> &str {
        self.aria("label").as_str().unwrap_or_default()
    }

    pub fn value(&self) -> &str {
        self.aria("value").as_str().unwrap_or_default()
    }

    pub fn number(&self) -> Option<f64> {
        self.aria("numeric_value").as_f64()
    }

    pub fn description(&self) -> &str {
        self.aria("description").as_str().unwrap_or_default()
    }

    pub fn toggled(&self) -> Option<&str> {
        self.aria("toggled").as_str()
    }

    pub fn selected(&self) -> bool {
        self.aria("selected").as_bool().unwrap_or_default()
    }

    pub fn position_in_list(&self) -> Option<u64> {
        self.aria("position_in_set").as_u64()
    }

    pub fn expanded(&self) -> Option<bool> {
        self.aria("expanded").as_bool()
    }

    pub fn accepts(&self, action: &str) -> bool {
        self.aria("on_action")
            .as_array()
            .is_some_and(|actions| actions.iter().any(|accepts| accepts == action))
    }

    pub fn is_interactive(&self) -> bool {
        ["Click", "Focus", "SetValue"]
            .iter()
            .any(|action| self.accepts(action))
    }
}

#[derive(Debug)]
pub struct Tree {
    data: Value,
}

pub fn tree(cx: &mut VisualTestContext) -> Tree {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    last_frame_tree(cx)
}

pub fn last_frame_tree(cx: &mut VisualTestContext) -> Tree {
    let json = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility is on");
    Tree {
        data: serde_json::from_str(&json).expect("the tree is JSON"),
    }
}

impl Tree {
    pub fn nodes(&self) -> Vec<Node> {
        let nodes = self.data["nodes"].as_object().expect("the tree has nodes");
        nodes
            .iter()
            .map(|(key, data)| Node {
                key: key.clone(),
                data: data.clone(),
            })
            .collect()
    }

    pub fn find(&self, role: &str, name: &str) -> Option<Node> {
        self.nodes()
            .into_iter()
            .find(|node| node.role() == role && node.name() == name)
    }

    pub fn node(&self, role: &str, name: &str) -> Node {
        let found = self.find(role, name);
        let present = self.nodes();
        assert!(
            found.is_some(),
            "no {role} {name:?} in {:#?}",
            present
                .iter()
                .map(|node| (node.role(), node.name()))
                .collect::<Vec<_>>()
        );
        found.expect("the component is in the tree")
    }

    pub fn focused(&self) -> Node {
        let key = ["active_descendant_focus", "gpui_focus"]
            .iter()
            .find_map(|field| self.data[field].as_str())
            .expect("a component has focus");
        self.nodes()
            .into_iter()
            .find(|node| node.key == key)
            .expect("the focused component is in the tree")
    }

    pub fn focused_name(&self) -> String {
        self.focused().name().to_owned()
    }
}
