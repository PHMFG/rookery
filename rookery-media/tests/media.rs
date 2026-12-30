use std::cell::{Cell, RefCell};
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, HeadlessAppContext, IntoElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, PlatformInput, Render, Styled,
    Window, div, point, px, size,
};
use image::RgbaImage;
use objc2_foundation::{NSDate, NSRunLoop};
use rookery_media::{Player, PlayerEvent, Precision, VideoView};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{ThemeExt, init, to_hsla};

type Checked = Result<(), Box<dyn Error>>;
type Test = (&'static str, fn() -> Checked);
type Color = [u8; 3];

const PATIENCE: Duration = Duration::from_secs(20);
const FRAME: Duration = Duration::from_millis(8);
const VIEW: (f32, f32) = (384.0, 216.0);
const TOLERANCE: u8 = 8;
const WAITING: Color = [0x12, 0x34, 0x56];

fn main() -> Checked {
    let tests: [Test; 10] = [
        (
            "the_video_shows_its_colors_and_round_corners",
            the_video_shows_its_colors_and_round_corners,
        ),
        (
            "a_video_of_another_shape_is_centered_whole",
            a_video_of_another_shape_is_centered_whole,
        ),
        (
            "the_placeholder_stays_until_the_first_frame",
            the_placeholder_stays_until_the_first_frame,
        ),
        ("a_click_plays_and_pauses", a_click_plays_and_pauses),
        (
            "a_seek_while_paused_shows_the_frame_of_that_time",
            a_seek_while_paused_shows_the_frame_of_that_time,
        ),
        (
            "the_end_is_told_once_and_playing_again_starts_over",
            the_end_is_told_once_and_playing_again_starts_over,
        ),
        (
            "playing_right_after_a_jump_from_the_end_starts_there",
            playing_right_after_a_jump_from_the_end_starts_there,
        ),
        (
            "a_paused_player_that_expects_no_frame_is_quiet",
            a_paused_player_that_expects_no_frame_is_quiet,
        ),
        (
            "a_file_that_does_not_play_tells_the_app",
            a_file_that_does_not_play_tells_the_app,
        ),
        (
            "closing_while_it_opens_leaves_nothing_behind",
            closing_while_it_opens_leaves_nothing_behind,
        ),
    ];
    let chosen: Vec<String> = std::env::args()
        .skip(1)
        .filter(|argument| !argument.starts_with('-'))
        .collect();
    let mut passed = 0;
    for (name, test) in tests {
        if chosen.is_empty() || chosen.iter().any(|part| name.contains(part.as_str())) {
            let started = Instant::now();
            test().map_err(|error| format!("{name}: {error}"))?;
            println!("test {name} ... ok ({:.0?})", started.elapsed());
            passed += 1;
        }
    }
    println!("\ntest result: ok. {passed} passed; 0 failed");
    Ok(())
}

fn the_video_shows_its_colors_and_round_corners() -> Checked {
    for mode in [ColorMode::Light, ColorMode::Dark] {
        let mut screen = Screen::open(VIEW, mode)?;
        screen.show("colors.mp4")?;
        let picture = screen.picture()?;
        let middle = picture.height() / 2;
        for (bar, expected) in [(0, [254, 1, 0]), (3, [253, 254, 0]), (6, [138, 139, 138])] {
            let seen = color(&picture, picture.width() * (2 * bar + 1) / 24, middle);
            assert_close(seen, expected, TOLERANCE);
        }
        let panel = screen.panel();
        for x in [0, picture.width() - 1] {
            assert_close(color(&picture, x, 0), panel, 1);
        }
    }
    Ok(())
}

fn a_video_of_another_shape_is_centered_whole() -> Checked {
    let mut screen = Screen::open((384.0, 384.0), ColorMode::Light)?;
    screen.show("colors.mp4")?;
    let picture = screen.picture()?;
    let (width, height) = picture.dimensions();
    let panel = screen.panel();
    assert_close(color(&picture, width / 24, height / 8), panel, 1);
    assert_close(color(&picture, width / 24, height * 7 / 8), panel, 1);
    assert_close(
        color(&picture, width / 24, height / 2),
        [254, 1, 0],
        TOLERANCE,
    );
    Ok(())
}

fn the_placeholder_stays_until_the_first_frame() -> Checked {
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    let picture = screen.picture()?;
    let middle = (picture.width() / 2, picture.height() / 2);
    assert_close(color(&picture, middle.0, middle.1), WAITING, 1);
    screen.start("steps.mp4");
    let started = Instant::now();
    loop {
        screen.tick();
        let picture = screen.picture()?;
        let seen = color(&picture, middle.0, middle.1);
        if seen != WAITING {
            assert_close(seen, [seen[0]; 3], 4);
            return Ok(());
        }
        if started.elapsed() > PATIENCE {
            return Err("the first frame never came".into());
        }
    }
}

fn a_click_plays_and_pauses() -> Checked {
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    screen.show("steps.mp4")?;
    assert!(!screen.is_playing());
    screen.click()?;
    assert!(screen.is_playing());
    screen.until(|screen| screen.position() > Duration::from_millis(200))?;
    screen.click()?;
    assert!(!screen.is_playing());
    Ok(())
}

fn a_seek_while_paused_shows_the_frame_of_that_time() -> Checked {
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    screen.show("steps.mp4")?;
    let mut last = screen.middle()?;
    for second in 1..4 {
        screen.seek(Duration::from_secs(second), Precision::Exact);
        let before = last;
        screen.until(|screen| screen.middle().is_ok_and(|seen| seen != before))?;
        last = screen.middle()?;
        assert!(last[0] > before[0] + 20, "{last:?} after {before:?}");
        assert!(!screen.is_playing());
    }
    Ok(())
}

fn the_end_is_told_once_and_playing_again_starts_over() -> Checked {
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    screen.show("tone.m4a")?;
    screen.click()?;
    screen.until(|screen| screen.events.borrow().contains(&PlayerEvent::Ended))?;
    assert!(!screen.is_playing());
    screen.wait(Duration::from_millis(400));
    assert_eq!(
        *screen.events.borrow(),
        [PlayerEvent::Opened, PlayerEvent::Ended]
    );
    screen.click()?;
    screen.until(|screen| screen.position() > Duration::ZERO)?;
    assert!(screen.position() < Duration::from_millis(700));
    assert!(screen.is_playing());
    Ok(())
}

fn playing_right_after_a_jump_from_the_end_starts_there() -> Checked {
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    screen.show("steps.mp4")?;
    screen.seek(Duration::from_millis(3_700), Precision::Exact);
    screen.click()?;
    screen.until(|screen| screen.events.borrow().contains(&PlayerEvent::Ended))?;
    let player = screen.player.clone();
    screen.cx.update(|cx| {
        player.update(cx, |player, cx| {
            player.seek(Duration::from_secs(2), Precision::Exact, cx);
            player.play(cx);
        });
    });
    screen.wait(Duration::from_millis(400));
    assert!(screen.position() >= Duration::from_secs(2));
    Ok(())
}

fn a_paused_player_that_expects_no_frame_is_quiet() -> Checked {
    for name in ["tone.m4a", "steps.mp4"] {
        let mut screen = Screen::open(VIEW, ColorMode::Light)?;
        screen.show(name)?;
        for to in [1, 1, 60, 60] {
            screen.seek(Duration::from_secs(to), Precision::Exact);
            screen.wait(Duration::from_millis(400));
            assert_eq!(screen.notices(), 0, "{name}, at {to} s");
        }
    }
    Ok(())
}

fn a_file_that_does_not_play_tells_the_app() -> Checked {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("letter.mp4");
    std::fs::write(&path, "this is not a video")?;
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    screen.start_at(path);
    screen.until(|screen| !screen.events.borrow().is_empty())?;
    assert!(matches!(
        screen.events.borrow().as_slice(),
        [PlayerEvent::Failed(_)]
    ));
    screen.click()?;
    assert!(!screen.is_playing());
    Ok(())
}

fn closing_while_it_opens_leaves_nothing_behind() -> Checked {
    let mut screen = Screen::open(VIEW, ColorMode::Light)?;
    let player = screen.player.clone();
    screen.start("steps.mp4");
    screen.cx.update(|cx| {
        player.update(cx, |player, cx| {
            player.play(cx);
            player.close(cx);
        });
    });
    screen.wait(Duration::from_millis(300));
    assert!(screen.events.borrow().is_empty());
    assert_eq!(screen.position(), Duration::ZERO);
    assert!(!screen.is_playing());
    screen.show("colors.mp4")?;
    Ok(())
}

struct Screen {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    player: Entity<Player>,
    events: Rc<RefCell<Vec<PlayerEvent>>>,
    last_tick: Instant,
}

struct Page {
    view: Entity<VideoView>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(to_hsla(cx.theme().background.panel))
            .child(self.view.clone())
    }
}

impl Screen {
    fn open((width, height): (f32, f32), mode: ColorMode) -> Result<Self, Box<dyn Error>> {
        let text_system = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
            gpui_platform::current_headless_renderer()
        });
        cx.update(|cx| init(cx, Brand::NEUTRAL, mode))?;
        let player = cx.update(|cx| cx.new(Player::new));
        let events = Rc::new(RefCell::new(Vec::new()));
        let (shown, told) = (player.clone(), Rc::clone(&events));
        cx.update(|cx| {
            cx.subscribe(&player, move |_, event: &PlayerEvent, _| {
                told.borrow_mut().push(event.clone());
            })
            .detach();
        });
        let window = cx.open_window(size(px(width), px(height)), move |_, cx| {
            let [red, green, blue] = WAITING;
            let waiting = gpui::rgb(u32::from_be_bytes([0, red, green, blue]));
            let view = cx.new(|cx| {
                VideoView::new("bars", shown, cx)
                    .placeholder(move |_, _| div().size_full().bg(waiting))
            });
            cx.new(|_| Page { view })
        })?;
        let mut screen = Self {
            window: window.into(),
            cx,
            player,
            events,
            last_tick: Instant::now(),
        };
        screen.tick();
        Ok(screen)
    }

    fn start(&mut self, name: &str) {
        self.start_at(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../rookery-macos/tests/movies")
                .join(name),
        );
    }

    fn start_at(&mut self, path: PathBuf) {
        let player = self.player.clone();
        self.cx
            .update(|cx| player.update(cx, |player, cx| player.open(path, cx)));
    }

    fn show(&mut self, name: &str) -> Checked {
        let player = self.player.clone();
        self.cx
            .update(|cx| player.update(cx, |player, cx| player.set_muted(true, cx)));
        self.start(name);
        self.until(|screen| screen.cx.update(|cx| player.read(cx).is_open()))?;
        assert!(self.cx.update(|cx| player.read(cx).is_muted()));
        if self.cx.update(|cx| player.read(cx).dimensions()).is_some() {
            self.until(|screen| screen.middle().is_ok_and(|seen| seen != WAITING))?;
        }
        Ok(())
    }

    fn tick(&mut self) {
        NSRunLoop::currentRunLoop()
            .runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(FRAME.as_secs_f64()));
        let now = Instant::now();
        self.cx.advance_clock(now - self.last_tick);
        self.last_tick = now;
        self.cx.run_until_parked();
        let _window_closed = self
            .cx
            .update_window(self.window, |_, window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn wait(&mut self, time: Duration) {
        let started = Instant::now();
        while started.elapsed() < time {
            self.tick();
        }
    }

    fn until(&mut self, mut done: impl FnMut(&mut Self) -> bool) -> Checked {
        let started = Instant::now();
        while !done(self) {
            if started.elapsed() > PATIENCE {
                return Err("it took too long".into());
            }
            self.tick();
        }
        Ok(())
    }

    fn picture(&mut self) -> Result<RgbaImage, Box<dyn Error>> {
        Ok(self.cx.capture_screenshot(self.window)?)
    }

    fn middle(&mut self) -> Result<Color, Box<dyn Error>> {
        let picture = self.picture()?;
        Ok(color(&picture, picture.width() / 2, picture.height() / 2))
    }

    fn panel(&mut self) -> Color {
        let [red, green, blue, _] = self
            .cx
            .update(|cx| cx.theme().background.panel.rgba().to_be_bytes());
        [red, green, blue]
    }

    fn is_playing(&mut self) -> bool {
        let player = self.player.clone();
        self.cx.update(|cx| player.read(cx).is_playing())
    }

    fn position(&mut self) -> Duration {
        let player = self.player.clone();
        self.cx.update(|cx| player.read(cx).position())
    }

    fn seek(&mut self, to: Duration, precision: Precision) {
        let player = self.player.clone();
        self.cx
            .update(|cx| player.update(cx, |player, cx| player.seek(to, precision, cx)));
    }

    fn notices(&mut self) -> usize {
        let seen = Rc::new(Cell::new(0));
        let (counter, player) = (Rc::clone(&seen), self.player.clone());
        let _watching = self
            .cx
            .update(|cx| cx.observe(&player, move |_, _| counter.set(counter.get() + 1)));
        self.wait(Duration::from_millis(400));
        seen.get()
    }

    fn click(&mut self) -> Checked {
        let position = point(px(40.0), px(100.0));
        self.cx.update_window(self.window, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }),
                cx,
            );
        })?;
        self.cx.run_until_parked();
        Ok(())
    }
}

fn color(picture: &RgbaImage, x: u32, y: u32) -> Color {
    let [red, green, blue, _] = picture.get_pixel(x, y).0;
    [red, green, blue]
}

fn assert_close(seen: Color, expected: Color, tolerance: u8) {
    let farthest = seen
        .iter()
        .zip(expected)
        .map(|(one, other)| one.abs_diff(other))
        .max();
    assert!(
        farthest <= Some(tolerance),
        "seen {seen:?}, expected {expected:?}"
    );
}
