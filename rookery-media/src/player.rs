use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{AppContext, Context, EventEmitter, SharedString, Task};
use rookery_macos::{Failure, Movie, MovieFile, Precision, VideoFrame};

const OPENING_LIMIT: Duration = Duration::from_secs(20);
const BETWEEN_CHECKS: Duration = Duration::from_millis(100);
const LAST_MOMENT: Duration = Duration::from_millis(100);
const SAME_PLACE: Duration = Duration::from_millis(1);
const SOON: Duration = Duration::from_secs(1);
const FRAME_LIMIT: Duration = Duration::from_secs(20);
const SCRUB_AT_REST: Duration = Duration::from_millis(250);
const FIRST_SIDE: u32 = 1920;
const SIZE_AT_REST: Duration = Duration::from_millis(150);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerEvent {
    Opened,
    Ended,
    Failed(SharedString),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wish {
    Play,
    Hold,
}

enum Stage {
    Empty,
    Opening { _reading: Task<()> },
    Open(Box<Open>),
    Failed(SharedString),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameWait {
    EachDraw,
    EachCheck,
    Over,
}

impl FrameWait {
    fn after(waited: Duration, limit: Duration) -> Self {
        if waited < SOON {
            Self::EachDraw
        } else if waited < limit {
            Self::EachCheck
        } else {
            Self::Over
        }
    }
}

#[derive(Clone, Copy)]
struct Jump {
    from: Duration,
    to: Duration,
}

impl Jump {
    fn goes_somewhere_else(self) -> bool {
        self.from.abs_diff(self.to) >= SAME_PLACE
    }

    fn brought(self, frame: &VideoFrame) -> bool {
        let at = frame.shown_at();
        at.abs_diff(self.to) < at.abs_diff(self.from)
    }
}

struct Open {
    movie: Movie,
    duration: Duration,
    dimensions: Option<(u32, u32)>,
    has_sound: bool,
    next_seek: Option<(Duration, Precision)>,
    going_to: Option<Duration>,
    scrubbed_at: Option<Instant>,
    held: bool,
    plays_when_there: bool,
    jump: Option<Jump>,
    frame: Option<VideoFrame>,
    frame_expected_since: Option<Instant>,
}

pub struct Player {
    stage: Stage,
    wish: Wish,
    muted: bool,
    side: u32,
    side_changed_at: Option<Instant>,
    watch: Option<Task<()>>,
}

impl EventEmitter<PlayerEvent> for Player {}

impl Player {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            stage: Stage::Empty,
            wish: Wish::Hold,
            muted: false,
            side: FIRST_SIDE,
            side_changed_at: None,
            watch: None,
        }
    }

    pub fn open(&mut self, path: impl Into<PathBuf>, cx: &mut Context<Self>) {
        self.close(cx);
        let path = path.into();
        let reading = cx.background_spawn(async move { MovieFile::open(&path, OPENING_LIMIT) });
        self.stage = Stage::Opening {
            _reading: cx.spawn(async move |player, cx| {
                let file = reading.await;
                let _player_dropped = player.update(cx, |player, cx| player.receive(file, cx));
            }),
        };
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.stage = Stage::Empty;
        self.wish = Wish::Hold;
        self.watch = None;
        cx.notify();
    }

    pub fn play(&mut self, cx: &mut Context<Self>) {
        self.wish = Wish::Play;
        if let Stage::Open(open) = &mut self.stage {
            if !open.is_scrubbing() {
                if open.is_at_the_end() {
                    open.seek(Duration::ZERO, Precision::Exact);
                }
                open.play_when_there();
            }
            self.watch(cx);
        }
        cx.notify();
    }

    pub fn pause(&mut self, cx: &mut Context<Self>) {
        self.wish = Wish::Hold;
        if let Stage::Open(open) = &mut self.stage {
            open.pause();
        }
        cx.notify();
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        match self.wish {
            Wish::Play => self.pause(cx),
            Wish::Hold => self.play(cx),
        }
    }

    pub fn seek(&mut self, to: Duration, precision: Precision, cx: &mut Context<Self>) {
        if let Stage::Open(open) = &mut self.stage {
            open.seek(to.min(open.duration), precision);
            self.watch(cx);
            cx.notify();
        }
    }

    pub fn hold(&mut self, cx: &mut Context<Self>) {
        if let Stage::Open(open) = &mut self.stage {
            open.held = true;
            open.pause();
            self.watch(cx);
            cx.notify();
        }
    }

    pub fn let_go(&mut self, cx: &mut Context<Self>) {
        if let Stage::Open(open) = &mut self.stage
            && open.held
        {
            open.held = false;
            open.settle(self.wish);
            self.watch(cx);
            cx.notify();
        }
    }

    pub fn scrub(&mut self, to: Duration, cx: &mut Context<Self>) {
        if let Stage::Open(open) = &mut self.stage {
            open.pause();
            open.scrubbed_at = Some(Instant::now());
            open.seek(to.min(open.duration), Precision::Nearby);
            self.watch(cx);
            cx.notify();
        }
    }

    pub fn set_muted(&mut self, muted: bool, cx: &mut Context<Self>) {
        self.muted = muted;
        if let Stage::Open(open) = &self.stage {
            open.movie.set_muted(muted);
        }
        cx.notify();
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Open(_))
    }

    pub fn is_playing(&self) -> bool {
        self.wish == Wish::Play && !matches!(self.stage, Stage::Empty | Stage::Failed(_))
    }

    pub fn failure(&self) -> Option<SharedString> {
        match &self.stage {
            Stage::Failed(cause) => Some(cause.clone()),
            Stage::Empty | Stage::Opening { .. } | Stage::Open(_) => None,
        }
    }

    pub fn position(&self) -> Duration {
        self.opened().map_or(Duration::ZERO, |open| open.position())
    }

    pub fn duration(&self) -> Duration {
        self.opened().map_or(Duration::ZERO, |open| open.duration)
    }

    pub fn dimensions(&self) -> Option<(u32, u32)> {
        self.opened()?.dimensions
    }

    pub fn has_sound(&self) -> bool {
        self.opened().is_some_and(|open| open.has_sound)
    }

    pub(crate) fn frame(&mut self, side: u32) -> Option<VideoFrame> {
        if self.side != side {
            self.side = side;
            self.side_changed_at = Some(Instant::now());
        }
        let Stage::Open(open) = &mut self.stage else {
            return None;
        };
        if self
            .side_changed_at
            .is_some_and(|changed_at| open.frame.is_none() || changed_at.elapsed() >= SIZE_AT_REST)
        {
            self.side_changed_at = None;
            if open.movie.resize(side) {
                open.expect_a_frame();
            }
        }
        open.advance();
        open.frame.clone()
    }

    pub(crate) fn has_frame(&self) -> bool {
        self.opened().is_some_and(|open| open.frame.is_some())
    }

    pub(crate) fn needs_every_frame(&self) -> bool {
        self.opened().is_some_and(|open| {
            open.dimensions.is_some()
                && (self.side_changed_at.is_some()
                    || open.movie.is_playing()
                    || open.plays_when_there
                    || open.movie.is_seeking()
                    || open.wait_for_a_frame() == FrameWait::EachDraw)
        })
    }

    fn opened(&self) -> Option<&Open> {
        match &self.stage {
            Stage::Open(open) => Some(open),
            Stage::Empty | Stage::Opening { .. } | Stage::Failed(_) => None,
        }
    }

    fn receive(&mut self, file: Result<MovieFile, Failure>, cx: &mut Context<Self>) {
        let opened = file.and_then(|file| Open::new(&file, self.side));
        match opened {
            Ok(open) => {
                open.movie.set_muted(self.muted);
                self.stage = Stage::Open(Box::new(open));
                self.watch(cx);
                cx.emit(PlayerEvent::Opened);
                if self.wish == Wish::Play {
                    self.play(cx);
                }
                cx.notify();
            }
            Err(failure) => self.fail(&failure, cx),
        }
    }

    fn fail(&mut self, failure: &Failure, cx: &mut Context<Self>) {
        let cause = SharedString::from(failure.to_string());
        self.stage = Stage::Failed(cause.clone());
        self.wish = Wish::Hold;
        cx.emit(PlayerEvent::Failed(cause));
        cx.notify();
    }

    fn watch(&mut self, cx: &mut Context<Self>) {
        if self.watch.is_some() {
            return;
        }
        self.watch = Some(cx.spawn(async move |player, cx| {
            loop {
                cx.background_executor().timer(BETWEEN_CHECKS).await;
                let going_on = player.update(cx, Self::check);
                if !matches!(going_on, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn check(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        let Stage::Open(open) = &mut self.stage else {
            self.watch = None;
            return false;
        };
        if let Some(failure) = open.movie.failure() {
            self.watch = None;
            self.fail(&failure, cx);
            return false;
        }
        open.advance();
        if open
            .scrubbed_at
            .is_some_and(|scrubbed_at| scrubbed_at.elapsed() >= SCRUB_AT_REST)
        {
            open.settle(self.wish);
        }
        let on_the_way = open.movie.is_seeking() || open.plays_when_there || open.is_scrubbing();
        if self.wish == Wish::Play && !on_the_way && !open.movie.is_playing() {
            self.wish = Wish::Hold;
            if open.is_at_the_end() {
                cx.emit(PlayerEvent::Ended);
            }
        }
        let going_on =
            self.wish == Wish::Play || on_the_way || open.wait_for_a_frame() != FrameWait::Over;
        if !going_on {
            self.watch = None;
        }
        going_on
    }
}

impl Open {
    fn new(file: &MovieFile, side: u32) -> Result<Self, Failure> {
        Ok(Self {
            movie: Movie::new(file, side)?,
            duration: file.duration(),
            dimensions: file.dimensions(),
            has_sound: file.has_sound(),
            next_seek: None,
            going_to: None,
            scrubbed_at: None,
            held: false,
            plays_when_there: false,
            jump: None,
            frame: None,
            frame_expected_since: file.dimensions().map(|_| Instant::now()),
        })
    }

    fn position(&self) -> Duration {
        self.going_to.unwrap_or_else(|| self.movie.position())
    }

    fn is_at_the_end(&self) -> bool {
        !self.movie.is_playing() && self.position() + LAST_MOMENT >= self.duration
    }

    fn seek(&mut self, to: Duration, precision: Precision) {
        self.going_to = Some(to);
        self.next_seek = Some((to, precision));
        self.advance();
    }

    fn settle(&mut self, wish: Wish) {
        if self.scrubbed_at.take().is_some()
            && let Some(to) = self.going_to
        {
            self.seek(to, Precision::Exact);
        }
        if wish == Wish::Play && !self.held {
            self.play_when_there();
        }
    }

    const fn is_scrubbing(&self) -> bool {
        self.held || self.scrubbed_at.is_some()
    }

    fn play_when_there(&mut self) {
        self.plays_when_there = true;
        self.advance();
    }

    fn pause(&mut self) {
        self.plays_when_there = false;
        self.movie.pause();
    }

    fn wait_for_a_frame(&self) -> FrameWait {
        let limit = if self.jump.is_some() {
            SOON
        } else {
            FRAME_LIMIT
        };
        self.frame_expected_since.map_or(FrameWait::Over, |since| {
            FrameWait::after(since.elapsed(), limit)
        })
    }

    fn expect_a_frame(&mut self) {
        self.frame_expected_since = self.dimensions.map(|_| Instant::now());
    }

    fn advance(&mut self) {
        if !self.movie.is_seeking() {
            if let Some((to, precision)) = self.next_seek.take() {
                self.go(to, precision);
            } else if self.scrubbed_at.is_none() {
                self.going_to = None;
                if std::mem::take(&mut self.plays_when_there) {
                    self.movie.play();
                }
            }
        }
        let on_the_way = self.movie.is_seeking();
        if on_the_way && self.frame_expected_since.is_some() {
            self.expect_a_frame();
        }
        if let Some(frame) = self.movie.next_frame() {
            if !on_the_way || self.jump.is_some_and(|jump| jump.brought(&frame)) {
                self.frame_expected_since = None;
                self.jump = None;
            }
            self.frame = Some(frame);
        }
    }

    fn go(&mut self, to: Duration, precision: Precision) {
        let jump = Jump {
            from: self.movie.position(),
            to,
        };
        self.movie.seek(to, precision);
        if jump.goes_somewhere_else() {
            self.jump = self.frame.is_some().then_some(jump);
            self.expect_a_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_that_takes_seconds_is_still_looked_for_without_drawing_each_time() {
        let waits =
            [0, 5, 60].map(|seconds| FrameWait::after(Duration::from_secs(seconds), FRAME_LIMIT));
        assert_eq!(
            waits,
            [FrameWait::EachDraw, FrameWait::EachCheck, FrameWait::Over]
        );
    }
}
