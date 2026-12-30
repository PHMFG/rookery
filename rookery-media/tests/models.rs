use std::cell::RefCell;
use std::error::Error;
use std::fs;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, Focusable, HeadlessAppContext,
    InteractiveElement, IntoElement, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PlatformInput, Render, Styled, Window, div, point,
    px, size,
};
use image::{Rgb, RgbImage, RgbaImage};
use rookery_media::{Angle, ModelEvent, ModelSource, ModelViewer, TurnedBy};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{ThemeExt, init, to_hsla};
use tempfile::TempDir;

type Checked = Result<(), Box<dyn Error>>;
type Test = (&'static str, fn() -> Checked);

const PATIENCE: Duration = Duration::from_secs(20);
const WAITING: u32 = 0x0012_3456;
const GREEN: Rgb<u8> = Rgb([20, 180, 40]);

struct Page {
    viewer: Entity<ModelViewer>,
    unused_keys: Rc<RefCell<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let unused_keys = Rc::clone(&self.unused_keys);
        div()
            .size_full()
            .bg(to_hsla(cx.theme().background.panel))
            .on_key_down(move |event, _, _| {
                unused_keys.borrow_mut().push(event.keystroke.key.clone());
            })
            .child(self.viewer.clone())
    }
}

struct Screen {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    viewer: Entity<ModelViewer>,
    events: Rc<RefCell<Vec<ModelEvent>>>,
    unused_keys: Rc<RefCell<Vec<String>>>,
    _folder: TempDir,
}

impl Screen {
    fn open(
        name: &str,
        prepare: impl FnOnce(ModelViewer) -> ModelViewer + 'static,
    ) -> Result<Self, Box<dyn Error>> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join(name);
        let source = if name == "green.png" {
            RgbImage::from_pixel(64, 64, GREEN).save(&path)?;
            ModelSource::Texture(path)
        } else {
            fs::write(&path, "this is not a model")?;
            ModelSource::Model(path)
        };
        let text_system = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
            gpui_platform::current_headless_renderer()
        });
        cx.allow_parking();
        cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))?;
        let viewer =
            cx.update(|cx| cx.new(|cx| prepare(ModelViewer::new("a green ball", source, cx))));
        let events = Rc::new(RefCell::new(Vec::new()));
        let unused_keys = Rc::new(RefCell::new(Vec::new()));
        let (shown, told, unused) = (viewer.clone(), Rc::clone(&events), Rc::clone(&unused_keys));
        cx.update(|cx| {
            cx.subscribe(&viewer, move |_, event: &ModelEvent, _| {
                told.borrow_mut().push(event.clone());
            })
            .detach();
        });
        let window = cx.open_window(size(px(320.0), px(240.0)), move |window, cx| {
            shown.focus_handle(cx).focus(window, cx);
            cx.new(|_| Page {
                viewer: shown,
                unused_keys: unused,
            })
        })?;
        Ok(Self {
            window: window.into(),
            cx,
            viewer,
            events,
            unused_keys,
            _folder: folder,
        })
    }

    fn wait(&mut self) -> Checked {
        let started = Instant::now();
        while self.events.borrow().is_empty() {
            if started.elapsed() > PATIENCE {
                return Err("it took too long".into());
            }
            std::thread::sleep(Duration::from_millis(5));
            self.draw()?;
        }
        self.draw()
    }

    fn draw(&mut self) -> Checked {
        self.cx.run_until_parked();
        self.cx
            .update_window(self.window, |_, window, _| window.refresh())?;
        self.cx.run_until_parked();
        Ok(())
    }

    fn picture(&mut self) -> Result<RgbaImage, Box<dyn Error>> {
        Ok(self.cx.capture_screenshot(self.window)?)
    }

    fn middle(&mut self) -> Result<[u8; 3], Box<dyn Error>> {
        let picture = self.picture()?;
        let [red, green, blue, _] = picture
            .get_pixel(picture.width() / 2, picture.height() / 2)
            .0;
        Ok([red, green, blue])
    }

    fn angle(&mut self) -> Angle {
        let viewer = self.viewer.clone();
        self.cx.update(|cx| viewer.read(cx).angle())
    }

    fn send(&mut self, event: PlatformInput) -> Checked {
        self.cx.update_window(self.window, |_, window, cx| {
            window.dispatch_event(event, cx);
        })?;
        self.draw()
    }

    fn press(&mut self, x: f32, click_count: usize) -> Checked {
        self.send(PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(x), px(100.0)),
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        }))
    }

    fn release(&mut self, x: f32) -> Checked {
        self.send(PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: point(px(x), px(100.0)),
            modifiers: Modifiers::default(),
            click_count: 1,
        }))
    }

    fn move_to(&mut self, x: f32, pressed_button: Option<MouseButton>) -> Checked {
        self.send(PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(x), px(100.0)),
            pressed_button,
            modifiers: Modifiers::default(),
        }))
    }

    fn key(&mut self, key: &'static str) -> Checked {
        let key = Keystroke::parse(key)?;
        self.cx.update_window(self.window, |_, window, cx| {
            window.dispatch_keystroke(key, cx);
        })?;
        self.draw()
    }
}

fn waiting(viewer: ModelViewer) -> ModelViewer {
    viewer.placeholder(|_, _| div().size_full().bg(gpui::rgb(WAITING)))
}

fn the_placeholder_stays_until_the_texture_shows_on_the_ball() -> Checked {
    let mut screen = Screen::open("green.png", waiting)?;
    assert_eq!(screen.middle()?, [0x12, 0x34, 0x56]);
    screen.wait()?;
    assert_eq!(*screen.events.borrow(), [ModelEvent::Ready]);
    let [red, green, blue] = screen.middle()?;
    assert!(
        green > 120 && red < 90 && blue < 100,
        "{red} {green} {blue}"
    );
    let corner = screen.picture()?.get_pixel(2, 2).0;
    let panel = screen
        .cx
        .update(|cx| cx.theme().background.panel.rgba().to_be_bytes());
    assert!(corner[0].abs_diff(panel[0]) < 3, "{corner:?} {panel:?}");
    Ok(())
}

fn dragging_turns_and_a_double_click_goes_back() -> Checked {
    let mut screen = Screen::open("green.png", waiting)?;
    screen.wait()?;
    screen.move_to(50.0, None)?;
    assert_eq!(screen.angle(), Angle::START);
    screen.press(50.0, 1)?;
    screen.move_to(150.0, Some(MouseButton::Left))?;
    let turned = screen.angle();
    assert!(
        (turned.yaw - Angle::START.yaw - 1.0).abs() < 0.001,
        "{turned:?}"
    );
    screen.move_to(900.0, Some(MouseButton::Left))?;
    assert!(screen.angle().yaw > turned.yaw);
    screen.release(900.0)?;
    let turned = screen.angle();
    screen.move_to(100.0, None)?;
    assert_eq!(screen.angle(), turned);
    screen.press(100.0, 2)?;
    assert_eq!(screen.angle(), Angle::START);
    Ok(())
}

fn on_a_card_moving_turns_and_dragging_stays_with_the_app() -> Checked {
    let mut screen = Screen::open("green.png", |viewer| viewer.turned_by(TurnedBy::Moving))?;
    screen.wait()?;
    screen.move_to(50.0, None)?;
    assert_eq!(screen.angle(), Angle::START);
    screen.move_to(100.0, None)?;
    let turned = screen.angle();
    assert!(turned.yaw > Angle::START.yaw);
    screen.press(100.0, 1)?;
    screen.move_to(200.0, Some(MouseButton::Left))?;
    assert_eq!(screen.angle(), turned);
    Ok(())
}

fn keys_turn_it_and_the_arrows_alone_reach_the_app() -> Checked {
    let mut screen = Screen::open("green.png", waiting)?;
    screen.wait()?;
    screen.key("shift-right")?;
    screen.key("shift-down")?;
    let turned = screen.angle();
    assert!(turned.yaw > Angle::START.yaw && turned.pitch > Angle::START.pitch);
    for _ in 0..20 {
        screen.key("shift-up")?;
    }
    assert!(screen.angle().pitch > -std::f32::consts::FRAC_PI_2);
    screen.key("0")?;
    assert_eq!(screen.angle(), Angle::START);
    let viewer = screen.viewer.clone();
    screen.cx.update(|cx| {
        viewer.update(cx, |viewer, cx| viewer.turn(f32::NAN, f32::INFINITY, cx));
    });
    assert_eq!(screen.angle(), Angle::START);
    screen.key("right")?;
    screen.key("left")?;
    assert_eq!(*screen.unused_keys.borrow(), ["right", "left"]);
    Ok(())
}

fn a_file_that_does_not_open_tells_the_app_and_keeps_the_placeholder() -> Checked {
    let mut screen = Screen::open("broken.glb", waiting)?;
    screen.wait()?;
    assert!(matches!(
        screen.events.borrow()[..],
        [ModelEvent::Failed(_)]
    ));
    assert_eq!(screen.middle()?, [0x12, 0x34, 0x56]);
    Ok(())
}

fn closing_while_it_opens_leaves_nothing_behind() -> Checked {
    for _ in 0..10 {
        let mut screen = Screen::open("green.png", waiting)?;
        screen.draw()?;
    }
    Ok(())
}

fn main() -> Checked {
    let tests: [Test; 6] = [
        (
            "the_placeholder_stays_until_the_texture_shows_on_the_ball",
            the_placeholder_stays_until_the_texture_shows_on_the_ball,
        ),
        (
            "dragging_turns_and_a_double_click_goes_back",
            dragging_turns_and_a_double_click_goes_back,
        ),
        (
            "on_a_card_moving_turns_and_dragging_stays_with_the_app",
            on_a_card_moving_turns_and_dragging_stays_with_the_app,
        ),
        (
            "keys_turn_it_and_the_arrows_alone_reach_the_app",
            keys_turn_it_and_the_arrows_alone_reach_the_app,
        ),
        (
            "a_file_that_does_not_open_tells_the_app_and_keeps_the_placeholder",
            a_file_that_does_not_open_tells_the_app_and_keeps_the_placeholder,
        ),
        (
            "closing_while_it_opens_leaves_nothing_behind",
            closing_while_it_opens_leaves_nothing_behind,
        ),
    ];
    let wanted = std::env::args().skip(1).find(|word| !word.starts_with('-'));
    for (name, test) in tests {
        if wanted.as_ref().is_some_and(|wanted| !name.contains(wanted)) {
            continue;
        }
        test()?;
        println!("test {name} ... ok");
    }
    Ok(())
}
