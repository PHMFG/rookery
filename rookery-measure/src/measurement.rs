use std::process;
use std::rc::Rc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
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
        let _clock = SafetyClock::start(time_limit + GRACE, end_the_frozen_app);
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
        let _clock = SafetyClock::start(self.time_limit + GRACE, end_the_frozen_app);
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

fn end_the_frozen_app() {
    println!("NOT VALID, the app stopped answering");
    process::exit(1);
}

struct SafetyClock {
    _stops_when_dropped: Sender<()>,
}

impl SafetyClock {
    fn start(limit: Duration, when_it_ends: impl FnOnce() + Send + 'static) -> Self {
        let (running, stopped) = channel();
        thread::spawn(move || {
            if stopped.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
                when_it_ends();
            }
        });
        Self {
            _stops_when_dropped: running,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_millis(50);
    const LONG_ENOUGH: Duration = Duration::from_secs(5);

    #[test]
    fn the_safety_clock_ends_an_app_that_does_not_answer() {
        let (ended, end) = channel();
        let _clock = SafetyClock::start(LIMIT, move || ended.send(()).unwrap());
        assert_eq!(end.recv_timeout(LONG_ENOUGH), Ok(()));
    }

    #[test]
    fn the_safety_clock_stops_with_a_measurement_that_ended() {
        let (ended, end) = channel();
        drop(SafetyClock::start(LIMIT, move || ended.send(()).unwrap()));
        assert_eq!(
            end.recv_timeout(LONG_ENOUGH),
            Err(RecvTimeoutError::Disconnected)
        );
    }
}
