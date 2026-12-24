use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::collection::Collection;
use crate::listener::Listener;
use crate::model::verify_model;
use crate::protocol::{Chat, Received, Reply, Request, VERSION};
use crate::reading_desk::{OpenEmbedder, ReadingDesk, lock_collection, prepare, prepare_queue};
use crate::workbench::{ModelInput, Workbench};
use crate::{Candidates, EXIT_NOT_OPENED, Embedder, Error, Failure, Vector};

const MIN_IDLE_TIMEOUT: Duration = Duration::from_secs(1);
const CHAT_TIMEOUT: Duration = Duration::from_secs(10);
const MODEL_TIMEOUT: Duration = Duration::from_secs(120);
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(10);
const EXIT_CRASHED: i32 = 3;

pub fn run_program(open: fn(&Path) -> Result<Box<dyn Embedder>, Failure>) -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let [library, model, idle_timeout] = arguments.as_slice() else {
        return give_up("use: rookery-indexer BIBLIOTECA MODELO DESCANSO_EM_MILISSEGUNDOS");
    };
    let Some(idle_timeout) = idle_timeout.to_str().and_then(|text| text.parse().ok()) else {
        return give_up("o descanso é um número de milissegundos");
    };
    let model = PathBuf::from(model);
    match serve(
        Path::new(library),
        model,
        Duration::from_millis(idle_timeout),
        open,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => give_up(&error.to_string()),
    }
}

fn give_up(reason: &str) -> ExitCode {
    let _no_one_reading = writeln!(io::stderr(), "{reason}");
    ExitCode::from(EXIT_NOT_OPENED)
}

fn serve(
    library: &Path,
    model: PathBuf,
    idle_timeout: Duration,
    open: fn(&Path) -> Result<Box<dyn Embedder>, Failure>,
) -> Result<(), Error> {
    let Some(listener) = Listener::open(library)? else {
        return Ok(());
    };
    let collection = Collection::open(library).map_err(Error::Program)?;
    let socket = listener
        .socket
        .try_clone()
        .map_err(Error::file(&listener.address))?;
    let desk = Arc::new(Desk {
        workbench: Workbench::new(),
        collection: Arc::new(Mutex::new(collection)),
        model: model.clone(),
    });
    let workbench = Arc::clone(&desk.workbench);
    spawn_threads(&desk, socket, Box::new(move || open(&model)));
    workbench.wait_until_idle(idle_timeout.max(MIN_IDLE_TIMEOUT));
    drop(listener);
    Ok(())
}

fn spawn_threads(desk: &Arc<Desk>, socket: UnixListener, open: OpenEmbedder) {
    let (workbench, collection) = (Arc::clone(&desk.workbench), Arc::clone(&desk.collection));
    spawn_essential(move || ReadingDesk::new(workbench, collection, open).run());
    let (workbench, collection) = (Arc::clone(&desk.workbench), Arc::clone(&desk.collection));
    spawn_essential(move || prepare_queue(&workbench, &collection));
    let desk = Arc::clone(desk);
    spawn_essential(move || desk.accept_connections(&socket));
}

fn spawn_essential(body: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        let _stopped = catch_unwind(AssertUnwindSafe(body));
        process::exit(EXIT_CRASHED);
    });
}

#[derive(PartialEq, Eq)]
enum After {
    Continue,
    StepAside,
}

struct Desk {
    workbench: Arc<Workbench>,
    collection: Arc<Mutex<Collection>>,
    model: PathBuf,
}

impl Desk {
    fn accept_connections(self: &Arc<Self>, socket: &UnixListener) {
        for stream in socket.incoming() {
            let Ok(stream) = stream else {
                thread::sleep(BETWEEN_ATTEMPTS);
                continue;
            };
            let work = self.workbench.start();
            let desk = Arc::clone(self);
            thread::spawn(move || {
                let _requester_gone = desk.handle(stream);
                drop(work);
            });
        }
    }

    fn handle(&self, stream: UnixStream) -> io::Result<()> {
        let mut chat = Chat::new(stream, Instant::now() + CHAT_TIMEOUT);
        let (reply, after) = match chat.receive()? {
            Received::Understood(request) => {
                self.workbench.wake();
                let reply = self.answer(request).unwrap_or_else(Reply::Failure);
                (reply, After::Continue)
            }
            Received::OtherVersion(version) => {
                let after = if version > VERSION {
                    After::StepAside
                } else {
                    After::Continue
                };
                let failure = Failure::Version { program: VERSION };
                (Reply::Failure(failure), after)
            }
        };
        chat.extend_deadline(Instant::now() + CHAT_TIMEOUT);
        let sent = chat.send(&reply);
        if after == After::StepAside {
            self.workbench.close();
        }
        sent
    }

    fn answer(&self, request: Request) -> Result<Reply, Failure> {
        match request {
            Request::WarmUp => {
                self.embed(ModelInput::Phrase(String::new()))?;
                Ok(Reply::Done)
            }
            Request::EmbedPhrase(phrase) => {
                self.embed(ModelInput::Phrase(phrase)).map(Reply::Vector)
            }
            Request::EmbedContent(content) => self.embed(prepare(content)?).map(Reply::Vector),
            Request::ReadStored(item) => lock_collection(&self.collection)
                .vector_of(item)
                .map(Reply::Stored),
            Request::Search {
                phrase,
                limit,
                candidates,
            } => self.nearest(&self.embed(ModelInput::Phrase(phrase))?, limit, &candidates),
            Request::Nearest {
                vector,
                limit,
                candidates,
            } => self.nearest(&vector, limit, &candidates),
            Request::Index(new_items) => {
                lock_collection(&self.collection).enqueue(&new_items)?;
                self.workbench.notify();
                Ok(Reply::Done)
            }
            Request::Forget(items) => {
                lock_collection(&self.collection).forget(&items)?;
                Ok(Reply::Done)
            }
            Request::ForgetDescription(items) => {
                lock_collection(&self.collection).forget_description(&items)?;
                Ok(Reply::Done)
            }
            Request::Missing(items) => lock_collection(&self.collection)
                .missing(items)
                .map(Reply::Items),
            Request::IndexStatus => lock_collection(&self.collection)
                .status()
                .map(Reply::IndexStatus),
            Request::VerifyModel => {
                verify_model(&self.model)?;
                Ok(Reply::Done)
            }
        }
    }

    fn nearest(
        &self,
        vector: &Vector,
        limit: usize,
        candidates: &Candidates,
    ) -> Result<Reply, Failure> {
        lock_collection(&self.collection)
            .nearest(vector, limit, candidates)
            .map(Reply::Matches)
    }

    fn embed(&self, input: ModelInput) -> Result<Vector, Failure> {
        self.workbench
            .request(input)
            .recv_timeout(MODEL_TIMEOUT)
            .unwrap_or_else(|_| process::exit(EXIT_CRASHED))
    }
}
