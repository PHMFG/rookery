use std::cell::{Cell, RefCell};
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyView, AppContext, Context, Entity, InteractiveElement, IntoElement, Modifiers, MouseButton,
    ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use objc2_foundation::{NSDate, NSRunLoop};
use rookery_media::{
    ModelSource, ModelViewer, PlaybackBar, Player, PlayerEvent, TurnedBy, VideoView,
};
use rookery_tokens::{Brand, ColorMode, height};
use serde_json::Value;

type Checked = Result<(), Box<dyn Error>>;
type Test = (&'static str, fn() -> Checked);
type Build = fn(Entity<Player>, &mut Window, &mut gpui::App) -> AnyView;

const PATIENCE: Duration = Duration::from_secs(20);
const NARROW: f32 = 344.0;

fn main() -> Checked {
    let tests: [Test; 10] = [
        (
            "tab_goes_through_the_bar_and_keys_work",
            tab_goes_through_the_bar_and_keys_work,
        ),
        (
            "the_screen_reader_hears_the_bar",
            the_screen_reader_hears_the_bar,
        ),
        (
            "everything_fits_in_a_narrow_window",
            everything_fits_in_a_narrow_window,
        ),
        (
            "the_bar_keeps_its_proportions_with_a_larger_text",
            the_bar_keeps_its_proportions_with_a_larger_text,
        ),
        (
            "dragging_the_time_holds_it_and_goes_on_playing",
            dragging_the_time_holds_it_and_goes_on_playing,
        ),
        (
            "a_drag_that_touches_the_end_goes_on_playing",
            a_drag_that_touches_the_end_goes_on_playing,
        ),
        (
            "letting_go_at_the_end_ends_once_and_a_bar_that_leaves_lets_go",
            letting_go_at_the_end_ends_once_and_a_bar_that_leaves_lets_go,
        ),
        (
            "a_model_on_a_card_leaves_the_keyboard_and_the_screen_reader_to_the_item",
            a_model_on_a_card_leaves_the_keyboard_and_the_screen_reader_to_the_item,
        ),
        (
            "each_key_of_the_video_acts_once",
            each_key_of_the_video_acts_once,
        ),
        (
            "arrows_on_the_video_reach_the_app",
            arrows_on_the_video_reach_the_app,
        ),
    ];
    for (name, test) in tests {
        let started = Instant::now();
        test().map_err(|error| format!("{name}: {error}"))?;
        println!("test {name} ... ok ({:.0?})", started.elapsed());
    }
    println!("\ntest result: ok. {} passed; 0 failed", tests.len());
    Ok(())
}

fn bar(player: Entity<Player>, _: &mut Window, cx: &mut gpui::App) -> AnyView {
    cx.new(|cx| PlaybackBar::new(player, cx)).into()
}

fn chair(turned_by: TurnedBy, cx: &mut gpui::App) -> AnyView {
    let missing = ModelSource::Model("chair.glb".into());
    cx.new(|cx| ModelViewer::new("Chair", missing, cx).turned_by(turned_by))
        .into()
}

fn open_model(_: Entity<Player>, _: &mut Window, cx: &mut gpui::App) -> AnyView {
    chair(TurnedBy::Dragging, cx)
}

fn model_on_a_card(_: Entity<Player>, _: &mut Window, cx: &mut gpui::App) -> AnyView {
    chair(TurnedBy::Moving, cx)
}

fn video(player: Entity<Player>, _: &mut Window, cx: &mut gpui::App) -> AnyView {
    cx.new(|cx| VideoView::new("Waves", player, cx)).into()
}

fn tab_goes_through_the_bar_and_keys_work() -> Checked {
    let mut screen = Screen::open(bar, "steps.mp4")?;
    screen.press("tab");
    assert_eq!(screen.focused(), "Play");
    screen.press_and_release("space");
    assert!(screen.player(Player::is_playing));
    screen.press("k");
    assert!(!screen.player(Player::is_playing));
    screen.press("tab");
    assert_eq!(screen.focused(), "Time");
    screen.press("home");
    screen.wait(Duration::from_millis(500));
    screen.press("shift-right");
    assert_eq!(screen.player(Player::position), Duration::from_secs(1));
    screen.press("space");
    assert!(screen.player(Player::is_playing));
    screen.press("tab");
    assert_eq!(screen.focused(), "Turn sound on");
    screen.press_and_release("enter");
    assert!(!screen.player(Player::is_muted));
    screen.press_and_release("enter");
    assert!(screen.player(Player::is_muted));
    Ok(())
}

fn the_screen_reader_hears_the_bar() -> Checked {
    let mut screen = Screen::open(bar, "steps.mp4")?;
    let time = screen.node("Slider", "Time")?;
    assert_eq!(time["aria"]["value"], "0:00", "{time:#}");
    screen.node("Button", "Play")?;
    screen.press("tab");
    screen.press("l");
    screen.wait(Duration::from_millis(100));
    let time = screen.node("Slider", "Time")?;
    assert_eq!(time["aria"]["value"], "0:04", "{time:#}");
    Ok(())
}

fn everything_fits_in_a_narrow_window() -> Checked {
    let mut screen = Screen::open(bar, "steps.mp4")?;
    let middle = height::CONTROL / 2.0;
    screen.click(middle, middle);
    assert!(screen.player(Player::is_playing));
    screen.click(NARROW - middle, middle);
    assert!(!screen.player(Player::is_muted));
    screen.click(NARROW / 2.0, middle);
    let position = screen.player(Player::position);
    assert!(position > Duration::from_secs(1), "{position:?}");
    assert!(position < Duration::from_secs(4), "{position:?}");
    Ok(())
}

fn the_bar_keeps_its_proportions_with_a_larger_text() -> Checked {
    let mut screen = Screen::open(bar, "steps.mp4")?;
    let mut places = Vec::new();
    for times in [1.0, 2.0] {
        screen.enlarge(times);
        let middle = height::CONTROL / 2.0 * times;
        for part in [0.25, 0.5, 0.65] {
            screen.click(NARROW * times * part, middle);
            places.push(screen.player(Player::position));
        }
    }
    assert_eq!(places[..3], places[3..]);
    Ok(())
}

fn dragging_the_time_holds_it_and_goes_on_playing() -> Checked {
    let mut screen = Screen::open(video, "steps.mp4")?;
    let player = screen.player.clone();
    screen.cx.update(|_, cx| player.update(cx, Player::play));
    screen.wait(Duration::from_millis(300));
    let to = Duration::from_millis(2_100);
    screen
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.scrub(to, cx)));
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(200) {
        assert_eq!(screen.player(Player::position), to);
        screen.tick();
    }
    screen.wait(Duration::from_millis(700));
    assert!(screen.player(Player::is_playing));
    let position = screen.player(Player::position);
    assert!(
        position > to && position < to + Duration::from_secs(1),
        "{position:?}"
    );
    Ok(())
}

fn a_drag_that_touches_the_end_goes_on_playing() -> Checked {
    for file in ["steps.mp4", "tone.m4a"] {
        for rest_at_the_end in [0, 60, 400] {
            let mut screen = Screen::open(bar, file)?;
            let ended = screen.count_ends();
            let player = screen.player.clone();
            screen.cx.update(|_, cx| player.update(cx, Player::play));
            screen.wait(Duration::from_millis(300));
            screen.hand(Hand::Press, 100.0);
            for x in [140.0, 200.0, 300.0, NARROW] {
                screen.hand(Hand::Drag, x);
                screen.tick();
            }
            screen.wait(Duration::from_millis(rest_at_the_end));
            for x in [200.0, 100.0, 60.0] {
                screen.hand(Hand::Drag, x);
                screen.tick();
            }
            screen.hand(Hand::LetGo, 60.0);
            let let_go_at = screen.player(Player::position);
            screen.wait(Duration::from_millis(500));
            let case = format!("{file}, {rest_at_the_end} ms at the end");
            assert!(screen.player(Player::is_playing), "{case}");
            assert!(screen.player(Player::position) > let_go_at, "{case}");
            assert_eq!(ended.get(), 0, "{case}");
        }
    }
    Ok(())
}

fn letting_go_at_the_end_ends_once_and_a_bar_that_leaves_lets_go() -> Checked {
    let mut screen = Screen::open(bar, "steps.mp4")?;
    let ended = screen.count_ends();
    let player = screen.player.clone();
    screen.cx.update(|_, cx| player.update(cx, Player::play));
    screen.hand(Hand::Press, NARROW / 2.0);
    screen.hand(Hand::Drag, NARROW);
    screen.wait(Duration::from_millis(400));
    assert_eq!((ended.get(), screen.player(Player::is_playing)), (0, true));
    screen.hand(Hand::LetGo, NARROW);
    screen.wait(Duration::from_millis(500));
    assert_eq!((ended.get(), screen.player(Player::is_playing)), (1, false));
    screen.hand(Hand::Press, NARROW / 3.0);
    screen.press("k");
    let held_at = screen.player(Player::position);
    screen.wait(Duration::from_millis(400));
    let moved = screen.player(Player::position).abs_diff(held_at);
    assert!(moved < Duration::from_millis(1), "{moved:?}");
    let page = screen.page.clone();
    screen
        .cx
        .update(|_, cx| page.update(cx, |page, _| page.content = None));
    screen.wait(Duration::from_millis(500));
    assert!(screen.player(Player::position) > held_at);
    Ok(())
}

fn a_model_on_a_card_leaves_the_keyboard_and_the_screen_reader_to_the_item() -> Checked {
    let mut screen = Screen::open(open_model, "steps.mp4")?;
    screen.press("tab");
    assert_eq!(screen.focused(), "Chair");
    let mut screen = Screen::open(model_on_a_card, "steps.mp4")?;
    screen.press("tab");
    assert_eq!(screen.focused(), "");
    assert!(screen.node("Image", "Chair").is_err());
    Ok(())
}

fn each_key_of_the_video_acts_once() -> Checked {
    let mut screen = Screen::open(video, "steps.mp4")?;
    screen.press("tab");
    for key in ["space", "k", "enter"] {
        for plays in [true, false] {
            screen.press_and_release(key);
            assert_eq!(screen.player(Player::is_playing), plays, "{key}");
        }
    }
    assert!(!screen.unused_keys.borrow().contains(&"space".to_owned()));
    Ok(())
}

fn arrows_on_the_video_reach_the_app() -> Checked {
    let mut screen = Screen::open(video, "steps.mp4")?;
    screen.press("tab");
    screen.press("l");
    assert_eq!(screen.player(Player::position), Duration::from_secs(4));
    screen.press("j");
    assert_eq!(screen.player(Player::position), Duration::ZERO);
    screen.press("right");
    screen.press("left");
    assert_eq!(*screen.unused_keys.borrow(), ["right", "left"]);
    Ok(())
}

#[derive(Clone, Copy)]
enum Hand {
    Press,
    Drag,
    LetGo,
}

struct Page {
    content: Option<AnyView>,
    unused_keys: Rc<RefCell<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let unused_keys = Rc::clone(&self.unused_keys);
        div()
            .size_full()
            .on_key_down(move |event, _, _| {
                unused_keys.borrow_mut().push(event.keystroke.key.clone());
            })
            .children(self.content.clone())
    }
}

struct Screen {
    cx: VisualTestContext,
    page: Entity<Page>,
    player: Entity<Player>,
    unused_keys: Rc<RefCell<Vec<String>>>,
    last_tick: Instant,
}

impl Screen {
    fn open(build: Build, file: &str) -> Result<Self, Box<dyn Error>> {
        let mut cx = TestAppContext::single();
        cx.executor().allow_parking();
        cx.update(|cx| rookery_ui::init(cx, Brand::NEUTRAL, ColorMode::Light))?;
        let player = cx.update(|cx| cx.new(Player::new));
        let unused_keys = Rc::new(RefCell::new(Vec::new()));
        let (shown, unused) = (player.clone(), Rc::clone(&unused_keys));
        let (page, window) = cx.add_window_view(|window, cx| Page {
            content: Some(build(shown, window, cx)),
            unused_keys: unused,
        });
        window.simulate_resize(size(px(NARROW), px(300.0)));
        window.simulate_accessibility_activation();
        window.update(|window, _| window.activate_window());
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../rookery-macos/tests/movies")
            .join(file);
        let opening = player.clone();
        window.update(|_, cx| {
            opening.update(cx, |player, cx| {
                player.set_muted(true, cx);
                player.open(path, cx);
            });
        });
        let mut screen = Self {
            cx: window.clone(),
            page,
            player,
            unused_keys,
            last_tick: Instant::now(),
        };
        let started = Instant::now();
        while !screen.player(Player::is_open) {
            if started.elapsed() > PATIENCE {
                return Err("it took too long to open".into());
            }
            screen.tick();
        }
        screen.wait(Duration::from_millis(200));
        Ok(screen)
    }

    fn enlarge(&mut self, times: f32) {
        self.cx
            .update(|window, _| window.set_rem_size(px(16.0 * times)));
        self.cx
            .simulate_resize(size(px(NARROW * times), px(300.0 * times)));
        self.tick();
    }

    fn tick(&mut self) {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.008));
        let now = Instant::now();
        self.cx.executor().advance_clock(now - self.last_tick);
        self.last_tick = now;
        self.cx.run_until_parked();
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn wait(&mut self, time: Duration) {
        let started = Instant::now();
        while started.elapsed() < time {
            self.tick();
        }
    }

    fn player<T>(&mut self, ask: impl FnOnce(&Player) -> T) -> T {
        let player = self.player.clone();
        self.cx.update(|_, cx| ask(player.read(cx)))
    }

    fn click(&mut self, x: f32, y: f32) {
        self.cx
            .simulate_click(point(px(x), px(y)), Modifiers::default());
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn hand(&mut self, hand: Hand, x: f32) {
        let (place, left) = (point(px(x), px(height::CONTROL / 2.0)), MouseButton::Left);
        let none = Modifiers::default();
        match hand {
            Hand::Press => self.cx.simulate_mouse_down(place, left, none),
            Hand::Drag => self.cx.simulate_mouse_move(place, left, none),
            Hand::LetGo => self.cx.simulate_mouse_up(place, left, none),
        }
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn count_ends(&mut self) -> Rc<Cell<usize>> {
        let ends = Rc::new(Cell::new(0));
        let (player, count) = (self.player.clone(), Rc::clone(&ends));
        self.cx.update(|_, cx| {
            cx.subscribe(&player, move |_, event: &PlayerEvent, _| {
                count.set(count.get() + usize::from(*event == PlayerEvent::Ended));
            })
            .detach();
        });
        ends
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn press_and_release(&mut self, key: &'static str) {
        self.press(key);
        if let Ok(keystroke) = gpui::Keystroke::parse(key) {
            self.cx.simulate_event(gpui::KeyUpEvent { keystroke });
        }
        self.cx.run_until_parked();
    }

    fn tree(&mut self) -> Value {
        self.cx
            .update(|window, _| window.debug_a11y_tree_json())
            .and_then(|tree| serde_json::from_str(&tree).ok())
            .unwrap_or_default()
    }

    fn nodes(&mut self) -> Vec<Value> {
        self.tree()["nodes"]
            .as_object()
            .map(|nodes| nodes.values().cloned().collect())
            .unwrap_or_default()
    }

    fn node(&mut self, role: &str, name: &str) -> Result<Value, Box<dyn Error>> {
        self.nodes()
            .into_iter()
            .find(|node| node["aria"]["role"] == role && node["aria"]["label"] == name)
            .ok_or_else(|| format!("no {role} {name}: {:#?}", self.nodes()).into())
    }

    fn focused(&mut self) -> String {
        let tree = self.tree();
        let key = tree["gpui_focus"].as_str().unwrap_or_default();
        tree["nodes"][key]["aria"]["label"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}
