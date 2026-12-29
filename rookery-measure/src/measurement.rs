use std::process;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use gpui::{App, QuitMode};

use crate::probe::start;
use crate::{Failure, Probe, package};

const TIME_LIMIT: Duration = Duration::from_secs(120);
const GRACE: Duration = Duration::from_secs(5);

pub struct Measurement {
    name: String,
    began: Instant,
    time_limit: Duration,
}

impl Measurement {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            began: Instant::now(),
            time_limit: TIME_LIMIT,
        }
    }

    pub fn time_limit(mut self, time_limit: Duration) -> Self {
        self.time_limit = time_limit;
        self
    }

    pub fn run(
        self,
        open: impl FnOnce(&mut App) + 'static,
        steps: impl AsyncFnOnce(&mut Probe) + 'static,
    ) -> Result<(), Failure> {
        if !package::is_in_window() {
            return package::open_and_wait(&self.name);
        }
        let Self {
            began, time_limit, ..
        } = self;
        end_a_frozen_app_after(time_limit + GRACE);
        gpui_platform::application()
            .with_quit_mode(QuitMode::LastWindowClosed)
            .run(move |cx| {
                quit_after(time_limit, cx);
                let print = Rc::new(|line| println!("{line}"));
                start(began, print, steps, |cx| cx.quit(), cx);
                open(cx);
                cx.activate(true);
            });
        Ok(())
    }

    #[cfg(feature = "rehearsal")]
    pub fn rehearse(
        self,
        open: impl FnOnce(&mut App) + 'static,
        steps: impl AsyncFnOnce(&mut Probe) + 'static,
    ) -> Result<(), Failure> {
        println!(
            "rehearsal of {}, without a window: the times are not real",
            self.name
        );
        end_a_frozen_app_after(self.time_limit + GRACE);
        let text_system = gpui_platform::current_platform(true).text_system();
        let print = Rc::new(|line| println!("{line}"));
        crate::rehearsal::run(text_system, self.time_limit, print, open, steps)
    }
}

fn quit_after(time_limit: Duration, cx: &App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(time_limit).await;
        println!("NOT VALID, the steps did not finish in {time_limit:?}");
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn end_a_frozen_app_after(time_limit: Duration) {
    thread::spawn(move || {
        thread::sleep(time_limit);
        println!("NOT VALID, the app stopped answering");
        process::exit(1);
    });
}
