use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use gpui::{App, HeadlessAppContext, PlatformTextSystem};

use crate::probe::{Print, now, start};
use crate::{Failure, Probe};

const FRAME: Duration = Duration::from_millis(8);
const PAUSE_FOR_OTHER_THREADS: Duration = Duration::from_millis(1);

pub(crate) fn run(
    text_system: Arc<dyn PlatformTextSystem>,
    time_limit: Duration,
    print: Print,
    open: impl FnOnce(&mut App),
    steps: impl AsyncFnOnce(&mut Probe) + 'static,
) -> Result<(), Failure> {
    let mut cx = HeadlessAppContext::new(text_system);
    cx.allow_parking();
    let is_over = Rc::new(Cell::new(false));
    let over = Rc::clone(&is_over);
    cx.update(|cx| {
        start(now(cx), print, steps, move |_| over.set(true), cx);
        open(cx);
    });
    let began = Instant::now();
    while !is_over.get() {
        if began.elapsed() >= time_limit {
            return Err(Failure::Unfinished);
        }
        cx.run_until_parked();
        cx.advance_clock(FRAME);
        draw_every_window(&mut cx);
        thread::sleep(PAUSE_FOR_OTHER_THREADS);
    }
    Ok(())
}

fn draw_every_window(cx: &mut HeadlessAppContext) {
    for window in cx.update(|cx| cx.windows()) {
        let _window_closed = cx.update_window(window, |_, window, cx| {
            if !window.is_window_active() {
                window.activate_window();
            }
            window.simulate_next_frame(cx);
            window.refresh();
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Cursor;

    use gpui::{
        AppContext, Context, Entity, IntoElement, NoopTextSystem, Render, Window, WindowOptions,
        div,
    };
    use image::{ImageFormat, RgbImage};
    use rookery_tokens::{Brand, ColorMode, neutral};
    use rookery_ui::{Mosaic, Stage, Tile, TileSource, init};

    use super::*;

    const TIME_LIMIT: Duration = Duration::from_secs(20);
    const SECOND: Duration = Duration::from_secs(1);

    struct Squares;

    impl TileSource for Squares {
        fn total(&self) -> usize {
            5_000
        }

        fn tile(&self, _: usize) -> Tile {
            Tile {
                width: 1.0,
                height: 1.0,
                color: neutral::N300,
            }
        }

        fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
            let mut image = Cursor::new(Vec::new());
            RgbImage::new(8, 8)
                .write_to(&mut image, ImageFormat::Png)
                .ok()?;
            Some(image.into_inner())
        }
    }

    struct Nothing;

    impl Render for Nothing {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    fn open_with<V: Render>(cx: &mut App, content: impl FnOnce(&mut App) -> Entity<V> + 'static) {
        init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
        cx.open_window(WindowOptions::default(), |window, cx| {
            let content = content(cx);
            cx.new(|cx| Stage::new(content, window, cx))
        })
        .detach();
    }

    fn open_mosaic(cx: &mut App) {
        open_with(cx, |cx| cx.new(|cx| Mosaic::new(Arc::new(Squares), cx)));
    }

    fn open_nothing(cx: &mut App) {
        open_with(cx, |cx| cx.new(|_| Nothing));
    }

    fn rehearse(
        time_limit: Duration,
        open: impl FnOnce(&mut App),
        steps: impl AsyncFnOnce(&mut Probe) + 'static,
    ) -> (Vec<String>, Result<(), Failure>) {
        let lines = Rc::new(RefCell::new(Vec::new()));
        let printed = Rc::clone(&lines);
        let print = Rc::new(move |line| printed.borrow_mut().push(line));
        let outcome = run(Arc::new(NoopTextSystem), time_limit, print, open, steps);
        (lines.take(), outcome)
    }

    #[test]
    fn the_steps_run_in_order_and_the_mosaic_scrolls_at_the_given_speed() {
        let (lines, outcome) = rehearse(TIME_LIMIT, open_mosaic, async |probe| {
            probe.opening().await;
            probe.scroll("steady", 1_000.0, SECOND).await;
            let mosaic = probe.mosaic().expect("the window has a mosaic");
            let offset = probe.update(|_, cx| mosaic.read(cx).scroll_offset());
            let offset = offset.expect("the window is open");
            assert!((950.0..=1_010.0).contains(&offset), "{offset}");
            probe.memory("at the end").await;
        });
        assert!(outcome.is_ok());
        let starts = [
            "window on screen ",
            "thumbnails on screen ",
            "steady: 124 frames, median 8.0 ms",
            "steady: 100.0% of the images were ready",
            "at the end: ",
        ];
        for (line, start) in lines.iter().zip(starts) {
            assert!(line.starts_with(start), "{lines:#?}");
        }
        assert!(
            lines
                .last()
                .is_some_and(|line| line.starts_with("finished in"))
        );
        assert!(
            !lines.iter().any(|line| line.contains("NOT VALID")),
            "{lines:#?}"
        );
    }

    #[test]
    fn an_action_is_measured_in_an_app_without_a_mosaic() {
        let actions = Rc::new(Cell::new(0));
        let done = Rc::clone(&actions);
        let (lines, outcome) = rehearse(TIME_LIMIT, open_nothing, async move |probe| {
            probe
                .act("typing", 5, SECOND / 10, |_, _| done.set(done.get() + 1))
                .await;
            probe.scroll("steady", 1_000.0, SECOND).await;
        });
        assert!(outcome.is_ok());
        assert_eq!(actions.get(), 5);
        assert!(lines[1].starts_with("typing: "), "{lines:#?}");
        assert_eq!(lines[2], "steady: NOT VALID, there is no mosaic to scroll");
    }

    #[test]
    fn steps_that_never_end_stop_at_the_time_limit() {
        let (_, outcome) = rehearse(SECOND, open_nothing, async |probe| {
            loop {
                probe.rest(SECOND).await;
            }
        });
        assert!(matches!(outcome, Err(Failure::Unfinished)));
    }

    #[test]
    fn an_app_that_opens_no_window_does_not_wait_forever() {
        let (lines, outcome) = rehearse(SECOND, |_| {}, async |_| {});
        assert!(matches!(outcome, Err(Failure::Unfinished)));
        assert!(lines.is_empty());
    }
}
