use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::image::DecodedImage;
use crate::queue::Pending;
use crate::{Failure, Vector};

const MAX_PREPARED: usize = 2;

pub(crate) enum ModelInput {
    Phrase(String),
    Text { title: Option<String>, text: String },
    Image(DecodedImage),
}

pub(crate) struct Urgent {
    pub input: ModelInput,
    pub reply: Sender<Result<Vector, Failure>>,
}

pub(crate) struct Prepared {
    pub pending: Pending,
    pub input: ModelInput,
    pub work: Work,
}

pub(crate) enum Task {
    Urgent(Urgent),
    Prepared(Prepared),
}

#[derive(PartialEq, Eq)]
enum Intake {
    Open,
    Closed,
}

#[derive(PartialEq, Eq)]
enum Background {
    Running,
    Paused,
}

struct State {
    urgent_queue: VecDeque<Urgent>,
    prepared: VecDeque<Prepared>,
    background: Background,
    news: u64,
    in_flight: usize,
    last_activity: Instant,
    intake: Intake,
}

pub(crate) struct Workbench {
    state: Mutex<State>,
    changed: Condvar,
}

pub(crate) struct Work(Arc<Workbench>);

impl Workbench {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                urgent_queue: VecDeque::new(),
                prepared: VecDeque::new(),
                background: Background::Running,
                news: 0,
                in_flight: 0,
                last_activity: Instant::now(),
                intake: Intake::Open,
            }),
            changed: Condvar::new(),
        })
    }

    pub fn start(self: &Arc<Self>) -> Work {
        self.update(|state| state.in_flight += 1);
        Work(Arc::clone(self))
    }

    pub fn request(&self, input: ModelInput) -> Receiver<Result<Vector, Failure>> {
        let (reply, receiver) = mpsc::channel();
        self.update(|state| state.urgent_queue.push_back(Urgent { input, reply }));
        receiver
    }

    pub fn urgent(&self) -> Option<Urgent> {
        self.state().urgent_queue.pop_front()
    }

    pub fn next_task(&self) -> Task {
        let mut state = self.state();
        loop {
            if let Some(urgent) = state.urgent_queue.pop_front() {
                return Task::Urgent(urgent);
            }
            if let Some(prepared) = state.prepared.pop_front() {
                self.changed.notify_all();
                return Task::Prepared(prepared);
            }
            state = self.wait(state);
        }
    }

    pub fn deliver(&self, prepared: Prepared) {
        let mut state = self.state();
        while state.prepared.len() >= MAX_PREPARED {
            state = self.wait(state);
        }
        state.prepared.push_back(prepared);
        self.changed.notify_all();
    }

    pub fn news(&self) -> u64 {
        self.state().news
    }

    pub fn notify(&self) {
        self.update(|state| state.news += 1);
    }

    pub fn wake(&self) {
        self.update(|state| {
            state.news += 1;
            state.background = Background::Running;
        });
    }

    pub fn pause_background(&self) {
        self.update(|state| state.background = Background::Paused);
    }

    pub fn wait_for_background(&self) {
        let mut state = self.state();
        while state.background == Background::Paused {
            state = self.wait(state);
        }
    }

    pub fn wait_for_news(&self, seen: u64) {
        let mut state = self.state();
        while state.news == seen {
            state = self.wait(state);
        }
    }

    pub fn close(&self) {
        self.update(|state| state.intake = Intake::Closed);
    }

    pub fn wait_until_idle(&self, idle_timeout: Duration) {
        let mut state = self.state();
        while state.intake == Intake::Open {
            let idle = state.last_activity.elapsed();
            if state.in_flight > 0 {
                state = self.wait(state);
            } else if idle < idle_timeout {
                (state, _) = self
                    .changed
                    .wait_timeout(state, idle_timeout.saturating_sub(idle))
                    .unwrap_or_else(PoisonError::into_inner);
            } else {
                return;
            }
        }
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        self.changed.notify_all();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.0.update(|state| {
            state.in_flight -= 1;
            state.last_activity = Instant::now();
        });
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn urgent_work_jumps_ahead_of_what_was_already_prepared() {
        let workbench = Workbench::new();
        workbench.deliver(Prepared {
            pending: Pending {
                number: 1,
                item: [1; 16].into(),
                content: crate::Content::Image("/a.png".into()),
            },
            input: ModelInput::Phrase("later".into()),
            work: workbench.start(),
        });
        let _receiver = workbench.request(ModelInput::Phrase("earlier".into()));
        assert!(matches!(workbench.next_task(), Task::Urgent(_)));
        assert!(matches!(workbench.next_task(), Task::Prepared(_)));
    }

    #[test]
    fn does_not_go_idle_while_there_is_work() {
        const IDLE_TIMEOUT: Duration = Duration::from_millis(50);
        const DELAY: Duration = Duration::from_millis(200);
        let workbench = Workbench::new();
        let work = workbench.start();
        let start = Instant::now();
        let slow = thread::spawn(move || {
            thread::sleep(DELAY);
            drop(work);
        });
        workbench.wait_until_idle(IDLE_TIMEOUT);
        assert!(start.elapsed() >= DELAY + IDLE_TIMEOUT);
        slow.join().unwrap();
    }
}
