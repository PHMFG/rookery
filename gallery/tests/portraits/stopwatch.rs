use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, HeadlessAppContext, IntoElement, MouseMoveEvent,
    ParentElement, Pixels, PlatformInput, Point, Render, Styled, Window, div, point, px, size,
};
use rookery_tokens::{Brand, ColorMode, duration};
use rookery_ui::{
    Backdrop, Button, Mosaic, Motion, Stage, ThumbnailRow, ViewMode, init, set_color_mode,
    set_motion,
};

use crate::badges::{ManyBadgedTiles, columns};
use crate::motions::photos::{Birds, LivingBird};
use crate::{Background, headless_context};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 800.0;
const ITEMS: usize = 100_000;
const SCROLLING_FRAMES: usize = 240;
const VIEW_SWAPS: usize = 21;
const SCROLL_STEP: f64 = 100.0;
const POINTER_STEP: f32 = 37.0;
const ON_A_CARD: f32 = 100.0;
const FRAMES_AT_REST: usize = 30;
const MEGA: f64 = 1024.0 * 1024.0;
const VIEWS: [(ViewMode, &str); 3] = [
    (ViewMode::Mosaic, "mosaic"),
    (ViewMode::Grid, "grid"),
    (ViewMode::List, "list"),
];

struct Screen {
    mosaic: Entity<Mosaic>,
}

impl Render for Screen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let bar = (0..12_usize).map(|button| Button::new(("button", button), "Export"));
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(Backdrop::new(|theme| theme.background.panel))
            .child(div().flex().flex_none().children(bar))
            .child(div().flex_1().min_h_0().child(self.mosaic.clone()))
    }
}

pub(crate) struct Probe<'a> {
    pub cx: &'a mut HeadlessAppContext,
    pub window: AnyWindowHandle,
}

impl Probe<'_> {
    fn frame(&mut self) -> Duration {
        self.cx.advance_clock(duration::BEAT);
        let start = Instant::now();
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.simulate_next_frame(cx);
                window.refresh();
            })
            .expect("the headless window is open");
        start.elapsed()
    }

    fn measure(&mut self, name: &str, beats: usize) {
        self.measure_while_changing(name, beats, |_| {});
    }

    fn scroll(&mut self, name: &str, mosaic: &Entity<Mosaic>) {
        let mosaic = mosaic.clone();
        self.measure_while_changing(&format!("{name}: scrolling"), SCROLLING_FRAMES, move |cx| {
            cx.update(|cx| {
                mosaic.update(cx, |mosaic, cx| {
                    mosaic.scroll_to(mosaic.scroll_offset() + SCROLL_STEP, cx);
                });
            });
        });
    }

    pub fn measure_while_changing(
        &mut self,
        name: &str,
        beats: usize,
        mut change: impl FnMut(&mut HeadlessAppContext),
    ) {
        let mut timings: Vec<f64> = (0..beats)
            .map(|_| {
                let start = Instant::now();
                change(self.cx);
                let change_time = start.elapsed();
                let frame = self.frame();
                self.cx.run_until_parked();
                (change_time + frame).as_secs_f64() * 1000.0
            })
            .collect();
        timings.sort_by(f64::total_cmp);
        let last = timings.len() - 1;
        println!(
            "{name}: {} frames, median {:.2} ms, worst {:.2} ms",
            timings.len(),
            timings[timings.len() / 2],
            timings[last]
        );
    }
}

fn read_setting(cx: &mut HeadlessAppContext) {
    let times = 1000;
    let start = Instant::now();
    cx.update(|cx| {
        for _ in 0..times {
            set_motion(cx, Motion::System);
        }
        set_motion(cx, Motion::Full);
    });
    let micros = start.elapsed().as_secs_f64() * 1e6 / f64::from(times);
    println!("reading the system setting: {micros:.2} µs each time");
}

pub(crate) fn memory() -> Option<f64> {
    let output = Command::new("/usr/bin/footprint")
        .args(["--format", "bytes", &std::process::id().to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let (_, rest) = text.split_once("phys_footprint:")?;
    let bytes: f64 = rest.split_whitespace().next()?.parse().ok()?;
    Some(bytes / MEGA)
}

fn scroll_with_badges(probe: &mut Probe, mosaic: &Entity<Mosaic>) {
    probe
        .cx
        .update_window(probe.window, |_, window, cx| {
            mosaic.update(cx, |mosaic, cx| {
                mosaic.set_view(ViewMode::Mosaic, cx);
                mosaic.set_source(ManyBadgedTiles::new(ITEMS), window, cx);
                mosaic.scroll_to(0.0, cx);
            });
        })
        .expect("the headless window is open");
    probe.cx.run_until_parked();
    probe.scroll("mosaic with badges", mosaic);
}

fn scroll_in_columns(probe: &mut Probe, mosaic: &Entity<Mosaic>) {
    probe.cx.update(|cx| {
        mosaic.update(cx, |mosaic, cx| {
            mosaic.show_columns(columns(), cx);
            mosaic.set_view(ViewMode::List, cx);
        });
    });
    probe.cx.run_until_parked();
    probe.scroll("list with four columns", mosaic);
    println!(
        "list with four columns: {:.1} MB",
        memory().unwrap_or_default()
    );
}

fn scroll_each_view(probe: &mut Probe, mosaic: &Entity<Mosaic>) {
    probe.cx.update(|cx| set_motion(cx, Motion::Reduced));
    for (view, name) in VIEWS {
        probe.cx.update(|cx| {
            mosaic.update(cx, |mosaic, cx| mosaic.scroll_to(0.0, cx));
        });
        let other = match view {
            ViewMode::List => ViewMode::Mosaic,
            _ => ViewMode::List,
        };
        let (swapped_mosaic, mut use_this) = (mosaic.clone(), false);
        probe.measure_while_changing(&format!("{name}: view switch"), VIEW_SWAPS, move |cx| {
            use_this = !use_this;
            let new = if use_this { view } else { other };
            cx.update(|cx| swapped_mosaic.update(cx, |mosaic, cx| mosaic.set_view(new, cx)));
        });
        probe.scroll(name, mosaic);
        let count = probe.cx.update(|cx| mosaic.read(cx).count());
        println!(
            "{name}: {:.1} MB, {} items on screen, {} thumbnails open",
            memory().unwrap_or_default(),
            count.visible,
            count.in_memory
        );
    }
}

fn step_through_thumbnails(cx: &mut HeadlessAppContext) {
    cx.update(|cx| set_motion(cx, Motion::Full));
    let mut kept = None;
    let window = cx
        .open_window(size(px(WIDTH), px(HEIGHT)), |_, cx| {
            let row = cx.new(|cx| ThumbnailRow::new(Birds::new(0..ITEMS), 0, cx));
            kept = Some(row.clone());
            cx.new(|_| Background {
                content: row.into(),
            })
        })
        .expect("the headless window opens");
    let row = kept.expect("the row was built");
    cx.run_until_parked();
    let mut probe = Probe {
        cx,
        window: window.into(),
    };
    probe.measure_while_changing(
        "thumbnail row: one step on each frame",
        SCROLLING_FRAMES,
        move |cx| {
            cx.update(|cx| {
                row.update(cx, |row, cx| row.set_current(row.current() + 1, cx));
            });
        },
    );
}

fn move_pointer(cx: &mut HeadlessAppContext, window: AnyWindowHandle, position: Point<Pixels>) {
    let moved = PlatformInput::MouseMove(MouseMoveEvent {
        position,
        ..MouseMoveEvent::default()
    });
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(moved, cx);
    })
    .expect("the headless window is open");
}

fn scroll_under_the_pointer(cx: &mut HeadlessAppContext, name: &str, comes_alive: bool) {
    cx.update(|cx| set_motion(cx, Motion::Full));
    let asked = Rc::new(Cell::new(0));
    let asking = Rc::clone(&asked);
    let mut kept = None;
    let window = cx
        .open_window(size(px(WIDTH), px(HEIGHT)), |_, cx| {
            let mosaic = cx.new(|cx| {
                let mosaic = Mosaic::new(Birds::new(0..ITEMS), cx);
                if comes_alive {
                    mosaic.with_live_cards(move |index, card, cx| {
                        asking.set(asking.get() + 1);
                        LivingBird::on_card(index, card, cx)
                    })
                } else {
                    mosaic
                }
            });
            kept = Some(mosaic.clone());
            cx.new(|_| Background {
                content: mosaic.into(),
            })
        })
        .expect("the headless window opens");
    let mosaic = kept.expect("the mosaic was built");
    let window = window.into();
    cx.run_until_parked();
    let mut probe = Probe { cx, window };
    let mut across = 0.0;
    probe.measure_while_changing(
        &format!("{name}: scrolling with the pointer moving"),
        SCROLLING_FRAMES,
        move |cx| {
            across = (across + POINTER_STEP) % WIDTH;
            move_pointer(cx, window, point(px(across), px(HEIGHT / 2.0)));
            cx.update(|cx| {
                mosaic.update(cx, |mosaic, cx| {
                    mosaic.scroll_to(mosaic.scroll_offset() + SCROLL_STEP, cx);
                });
            });
        },
    );
    println!("{name}: {} asked for while scrolling", asked.get());
    for _ in 0..FRAMES_AT_REST {
        probe.frame();
        probe.cx.run_until_parked();
    }
    move_pointer(probe.cx, window, point(px(ON_A_CARD), px(HEIGHT / 2.0)));
    probe.cx.advance_clock(Duration::from_secs(1));
    probe.cx.run_until_parked();
    probe.measure(&format!("{name}: the pointer at rest"), SCROLLING_FRAMES);
    println!("{name}: {} asked for at rest", asked.get());
}

pub(crate) fn run_timings() {
    let mut cx = headless_context();
    cx.update(|cx| {
        init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
        set_motion(cx, Motion::Full);
    });
    let mut kept = None;
    let window = cx
        .open_window(size(px(WIDTH), px(HEIGHT)), |window, cx| {
            window.activate_window();
            let mosaic = cx.new(|cx| Mosaic::new(Birds::new(0..ITEMS), cx));
            kept = Some(mosaic.clone());
            let screen = cx.new(|_| Screen { mosaic });
            cx.new(|cx| Stage::new(screen, window, cx))
        })
        .expect("the headless window opens");
    let mosaic = kept.expect("the mosaic was built");
    cx.run_until_parked();
    let mut probe = Probe {
        cx: &mut cx,
        window: window.into(),
    };
    read_setting(probe.cx);
    probe.measure("arrival of the photos", 40);
    probe.measure("idle, redrawing", 60);
    probe.cx.update(|cx| set_color_mode(cx, ColorMode::Dark));
    probe.measure("Nightfall across the whole window", 36);
    probe.cx.update(|cx| {
        mosaic.update(cx, |mosaic, cx| mosaic.set_view(ViewMode::List, cx));
    });
    probe.measure("Formation, computing 100,000 items", 30);
    scroll_each_view(&mut probe, &mosaic);
    scroll_with_badges(&mut probe, &mosaic);
    scroll_in_columns(&mut probe, &mosaic);
    step_through_thumbnails(&mut cx);
    scroll_under_the_pointer(&mut cx, "still cards", false);
    scroll_under_the_pointer(&mut cx, "live cards", true);
}
