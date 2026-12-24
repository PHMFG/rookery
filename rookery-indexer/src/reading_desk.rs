use std::cell::OnceCell;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::collection::Collection;
use crate::image::DecodedImage;
use crate::queue::Pending;
use crate::workbench::{ModelInput, Prepared, Task, Urgent, Workbench};
use crate::{Content, Embedder, Failure, Vector};

const BYTES_READ: usize = 12_000;

pub(crate) type OpenEmbedder = Box<dyn Fn() -> Result<Box<dyn Embedder>, Failure> + Send>;

pub(crate) fn prepare(content: Content) -> Result<ModelInput, Failure> {
    match content {
        Content::Text { title, text } => Ok(ModelInput::Text { title, text }),
        Content::Document { title, text, file } => Ok(ModelInput::Text {
            title,
            text: [text, file_text(&file)]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
        }),
        Content::Image(path) => DecodedImage::open(&path).map(ModelInput::Image),
    }
}

fn file_text(file: &Path) -> String {
    let is_pdf = file
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if is_pdf {
        return rookery_macos::pdf_text(file, BYTES_READ).unwrap_or_default();
    }
    let mut head = Vec::new();
    let _partial_read =
        File::open(file).and_then(|file| file.take(BYTES_READ as u64).read_to_end(&mut head));
    String::from_utf8_lossy(&head).into_owned()
}

pub(crate) fn prepare_queue(workbench: &Arc<Workbench>, collection: &Mutex<Collection>) {
    loop {
        workbench.wait_for_background();
        let seen = workbench.news();
        let next = lock_collection(collection).next_in_queue();
        let Ok(Some(pending)) = next else {
            workbench.wait_for_news(seen);
            continue;
        };
        let work = workbench.start();
        match prepare(pending.content.clone()) {
            Ok(input) => workbench.deliver(Prepared {
                pending,
                input,
                work,
            }),
            Err(failure) => store(collection, &pending, Err(failure)),
        }
    }
}

pub(crate) struct ReadingDesk {
    workbench: Arc<Workbench>,
    collection: Arc<Mutex<Collection>>,
    open: OpenEmbedder,
    embedder: OnceCell<Box<dyn Embedder>>,
}

impl ReadingDesk {
    pub fn new(
        workbench: Arc<Workbench>,
        collection: Arc<Mutex<Collection>>,
        open: OpenEmbedder,
    ) -> Self {
        Self {
            workbench,
            collection,
            open,
            embedder: OnceCell::new(),
        }
    }

    pub fn run(&self) {
        loop {
            match self.workbench.next_task() {
                Task::Urgent(urgent) => self.answer(urgent),
                Task::Prepared(prepared) => self.index(prepared),
            }
        }
    }

    fn answer(&self, urgent: Urgent) {
        let vector = self
            .embedder()
            .and_then(|embedder| embed(embedder, &urgent.input, &mut || {}));
        let _requester_gone = urgent.reply.send(vector);
    }

    fn index(&self, prepared: Prepared) {
        let Prepared {
            pending,
            input,
            work,
        } = prepared;
        match self.embedder() {
            Ok(embedder) => {
                let vector = embed(embedder, &input, &mut || self.handle_urgent());
                if matches!(vector, Err(Failure::Model(_))) {
                    self.workbench.pause_background();
                }
                store(&self.collection, &pending, vector);
            }
            Err(_) => {
                self.workbench.pause_background();
                let _retry_later = lock_collection(&self.collection).put_back(&pending);
            }
        }
        drop(work);
        self.workbench.notify();
    }

    fn handle_urgent(&self) {
        while let Some(urgent) = self.workbench.urgent() {
            self.answer(urgent);
        }
    }

    fn embedder(&self) -> Result<&dyn Embedder, Failure> {
        if let Some(embedder) = self.embedder.get() {
            return Ok(embedder.as_ref());
        }
        let embedder = (self.open)()?;
        Ok(self.embedder.get_or_init(|| embedder).as_ref())
    }
}

fn embed(
    embedder: &dyn Embedder,
    input: &ModelInput,
    pause: &mut dyn FnMut(),
) -> Result<Vector, Failure> {
    match input {
        ModelInput::Phrase(phrase) => embedder.embed_phrase(phrase),
        ModelInput::Text { title, text } => embedder.embed_text(title.as_deref(), text, pause),
        ModelInput::Image(image) => embedder.embed_image(image, pause),
    }
}

fn store(collection: &Mutex<Collection>, pending: &Pending, embedded: Result<Vector, Failure>) {
    let mut collection = lock_collection(collection);
    let stored = match embedded {
        Ok(vector) => collection.complete(pending, &vector),
        Err(Failure::Unreadable(reason)) => collection.reject(pending, &reason),
        Err(failure) => Err(failure),
    };
    if stored.is_err() {
        collection.release(pending);
    }
}

pub(crate) fn lock_collection(collection: &Mutex<Collection>) -> MutexGuard<'_, Collection> {
    collection.lock().unwrap_or_else(PoisonError::into_inner)
}
