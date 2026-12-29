use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{App, AsyncWindowContext, Entity, WeakEntity, Window};
use rookery_ui::{Mosaic, Stage, TileCount};

use crate::frames::{Frames, milliseconds};
use crate::memory::Memory;

pub(crate) const FINISHED: &str = "finished in";
const WAIT_STEP: Duration = Duration::from_millis(2);
const WAIT_LIMIT: Duration = Duration::from_secs(10);

pub(crate) type Print = Rc<dyn Fn(String)>;

#[derive(Clone, Default)]
struct Mosaics(Rc<RefCell<Vec<WeakEntity<Mosaic>>>>);

impl Mosaics {
    fn newest(&self) -> Option<Entity<Mosaic>> {
        let mosaics = self.0.borrow();
        mosaics.iter().rev().find_map(WeakEntity::upgrade)
    }

    fn count(&self, cx: &App) -> TileCount {
        let newest = self.newest();
        newest.map_or_else(TileCount::default, |mosaic| mosaic.read(cx).count())
    }
}

struct Recorder {
    mosaics: Mosaics,
    frames: Rc<RefCell<Frames>>,
    points_per_second: f64,
    end: Instant,
}

impl Recorder {
    fn on_next_frame(self, window: &Window) {
        window.on_next_frame(move |window, cx| self.record(window, cx));
    }

    fn record(self, window: &Window, cx: &mut App) {
        let now = now(cx);
        let previous = self.frames.borrow_mut().last.replace(now);
        if let Some(previous) = previous {
            let interval = now - previous;
            let count = self.mosaics.count(cx);
            let is_focused = window.is_window_active();
            self.frames.borrow_mut().add(interval, count, is_focused);
            self.advance(interval, cx);
        }
        if now < self.end {
            self.on_next_frame(window);
        }
    }

    fn advance(&self, interval: Duration, cx: &mut App) {
        if self.points_per_second == 0.0 {
            return;
        }
        let Some(mosaic) = self.mosaics.newest() else {
            return;
        };
        mosaic.update(cx, |mosaic, cx| {
            let step = self.points_per_second * interval.as_secs_f64();
            let position = mosaic.scroll_offset() + step;
            let wrapped = if position >= mosaic.max_scroll() {
                0.0
            } else {
                position
            };
            mosaic.scroll_to(wrapped, cx);
        });
    }
}

pub struct Probe {
    cx: AsyncWindowContext,
    began: Instant,
    mosaics: Mosaics,
    first_frame: Rc<Cell<Option<Instant>>>,
    print: Print,
}

impl Probe {
    pub fn mosaic(&self) -> Option<Entity<Mosaic>> {
        self.mosaics.newest()
    }

    pub fn update<R>(&mut self, change: impl FnOnce(&mut Window, &mut App) -> R) -> Option<R> {
        self.cx.update(change).ok()
    }

    pub async fn rest(&self, time: Duration) {
        self.cx.background_executor().timer(time).await;
    }

    pub async fn opening(&mut self) {
        self.thumbnails().await;
        let elapsed = milliseconds(self.now() - self.began);
        self.say([format!("thumbnails on screen  {elapsed:>7.0} ms")]);
    }

    pub async fn thumbnails(&mut self) {
        let start = self.now();
        while self.now() - start < WAIT_LIMIT {
            let count = self.count();
            if count.visible > 0 && count.visible == count.visible_ready {
                return;
            }
            self.rest(WAIT_STEP).await;
        }
        self.say([format!("the thumbnails did not arrive in {WAIT_LIMIT:?}")]);
    }

    pub async fn scroll(&mut self, name: &str, points_per_second: f64, duration: Duration) {
        if self.mosaic().is_none() {
            return self.say([format!("{name}: NOT VALID, there is no mosaic to scroll")]);
        }
        let frames = self.record(points_per_second, duration);
        self.rest(duration).await;
        self.say(frames.borrow().report(name));
    }

    pub async fn act(
        &mut self,
        name: &str,
        times: u32,
        each: Duration,
        mut action: impl FnMut(&mut Window, &mut App),
    ) {
        let frames = self.record(0.0, each * times);
        for _ in 0..times {
            self.update(&mut action);
            self.rest(each).await;
        }
        self.say(frames.borrow().report(name));
    }

    pub async fn memory(&mut self, name: &str) {
        let reading = self
            .cx
            .background_executor()
            .spawn(async { Memory::read() });
        let memory = reading.await;
        let thumbnails = self.count().in_memory;
        self.say(match memory {
            Some(memory) => memory.report(name, thumbnails),
            None => vec![format!("{name}: the footprint command did not answer")],
        });
    }

    fn record(&mut self, points_per_second: f64, duration: Duration) -> Rc<RefCell<Frames>> {
        let frames = Rc::new(RefCell::new(Frames::default()));
        let recorder = Recorder {
            mosaics: self.mosaics.clone(),
            frames: Rc::clone(&frames),
            points_per_second,
            end: self.now() + duration,
        };
        self.update(|window, _| recorder.on_next_frame(window));
        frames
    }

    fn count(&mut self) -> TileCount {
        let mosaics = self.mosaics.clone();
        self.update(|_, cx| mosaics.count(cx)).unwrap_or_default()
    }

    fn now(&self) -> Instant {
        self.cx.background_executor().now()
    }

    fn say(&self, lines: impl IntoIterator<Item = String>) {
        lines.into_iter().for_each(|line| (self.print)(line));
    }

    async fn first_frame(&self) {
        while self.first_frame.get().is_none() {
            self.rest(WAIT_STEP).await;
        }
        if let Some(first) = self.first_frame.get() {
            let elapsed = milliseconds(first - self.began);
            self.say([format!("window on screen      {elapsed:>7.0} ms")]);
        }
    }
}

pub(crate) fn now(cx: &App) -> Instant {
    cx.background_executor().now()
}

pub(crate) fn start(
    began: Instant,
    print: Print,
    steps: impl AsyncFnOnce(&mut Probe) + 'static,
    finish: impl FnOnce(&mut App) + 'static,
    cx: &mut App,
) {
    let mosaics = Mosaics::default();
    let found = mosaics.clone();
    cx.observe_new::<Mosaic>(move |_, _, cx| found.0.borrow_mut().push(cx.weak_entity()))
        .detach();
    let script = Cell::new(Some((steps, finish, print)));
    cx.observe_new::<Stage>(move |_, window, cx| {
        let Some(window) = window else {
            return;
        };
        let Some((steps, finish, print)) = script.take() else {
            return;
        };
        let first_frame = Rc::new(Cell::new(None));
        let record = Rc::clone(&first_frame);
        window.on_next_frame(move |_, cx| record.set(Some(now(cx))));
        let mosaics = mosaics.clone();
        window
            .spawn(cx, async move |cx| {
                let mut probe = Probe {
                    cx: cx.clone(),
                    began,
                    mosaics,
                    first_frame,
                    print,
                };
                probe.first_frame().await;
                steps(&mut probe).await;
                let elapsed = (probe.now() - began).as_secs_f64();
                probe.say([format!("{FINISHED} {elapsed:.0} s")]);
                cx.update(|_, cx| finish(cx)).ok();
            })
            .detach();
    })
    .detach();
}
