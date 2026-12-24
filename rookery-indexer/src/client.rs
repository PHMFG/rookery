use std::io::{ErrorKind, Read};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::protocol::{Chat, Received, Reply, Request, VERSION};
use crate::{
    Candidates, Content, EXIT_NOT_OPENED, Error, Failure, IndexStatus, ItemKey, Match, NewItem,
    Vector, address,
};

const PROGRAM_NAME: &str = "rookery-indexer";
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
const TIMEOUT: Duration = Duration::from_secs(30);
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(5);
const MAX_CRASHES: usize = 4;
const MAX_LAUNCHES: usize = 5;
const ITEMS_PER_REQUEST: usize = 500;
const BYTES_PER_REQUEST: usize = 4 * 1024 * 1024;

pub struct Client {
    library: PathBuf,
    model: PathBuf,
    program: PathBuf,
    idle_timeout: Duration,
    timeout: Duration,
    child: Mutex<Option<Child>>,
}

#[derive(PartialEq, Eq)]
enum Launch {
    Clean,
    AfterCrash,
}

enum Stumble {
    Closed,
    Crashed,
    Fatal(Error),
}

impl Client {
    pub fn new(library: impl Into<PathBuf>, model: impl Into<PathBuf>) -> Self {
        Self {
            library: library.into(),
            model: model.into(),
            program: next_to_this_program(),
            idle_timeout: IDLE_TIMEOUT,
            timeout: TIMEOUT,
            child: Mutex::default(),
        }
    }

    #[must_use]
    pub fn with_program(mut self, program: impl Into<PathBuf>) -> Self {
        self.program = program.into();
        self
    }

    #[must_use]
    pub const fn with_idle_timeout(mut self, idle_timeout: Duration) -> Self {
        self.idle_timeout = idle_timeout;
        self
    }

    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn warm_up(&self) -> Result<(), Error> {
        self.perform(&Request::WarmUp)
    }

    pub fn phrase_vector(&self, phrase: &str) -> Result<Vector, Error> {
        self.vector(&Request::EmbedPhrase(phrase.to_owned()))
    }

    pub fn content_vector(&self, content: Content) -> Result<Vector, Error> {
        self.vector(&Request::EmbedContent(content))
    }

    pub fn stored_vector(&self, item: ItemKey) -> Result<Option<Vector>, Error> {
        match self.request(&Request::ReadStored(item))? {
            Reply::Stored(vector) => Ok(vector),
            _ => Err(mismatched_reply()),
        }
    }

    pub fn search(
        &self,
        phrase: &str,
        limit: usize,
        candidates: Candidates,
    ) -> Result<Vec<Match>, Error> {
        self.matches(&Request::Search {
            phrase: phrase.to_owned(),
            limit,
            candidates,
        })
    }

    pub fn nearest(
        &self,
        vector: Vector,
        limit: usize,
        candidates: Candidates,
    ) -> Result<Vec<Match>, Error> {
        self.matches(&Request::Nearest {
            vector,
            limit,
            candidates,
        })
    }

    pub fn index(&self, new_items: &[NewItem]) -> Result<(), Error> {
        split_into_parts(new_items)
            .into_iter()
            .try_for_each(|part| self.perform(&Request::Index(part.to_vec())))
    }

    pub fn forget(&self, items: &[ItemKey]) -> Result<(), Error> {
        self.perform(&Request::Forget(items.to_vec()))
    }

    pub fn forget_description(&self, items: &[ItemKey]) -> Result<(), Error> {
        self.perform(&Request::ForgetDescription(items.to_vec()))
    }

    pub fn missing(&self, items: &[ItemKey]) -> Result<Vec<ItemKey>, Error> {
        match self.request(&Request::Missing(items.to_vec()))? {
            Reply::Items(items) => Ok(items),
            _ => Err(mismatched_reply()),
        }
    }

    pub fn status(&self) -> Result<IndexStatus, Error> {
        match self.request(&Request::IndexStatus)? {
            Reply::IndexStatus(status) => Ok(status),
            _ => Err(mismatched_reply()),
        }
    }

    pub fn verify_model(&self) -> Result<(), Error> {
        self.perform(&Request::VerifyModel)
    }

    fn perform(&self, request: &Request) -> Result<(), Error> {
        match self.request(request)? {
            Reply::Done => Ok(()),
            _ => Err(mismatched_reply()),
        }
    }

    fn vector(&self, request: &Request) -> Result<Vector, Error> {
        match self.request(request)? {
            Reply::Vector(vector) => Ok(vector),
            _ => Err(mismatched_reply()),
        }
    }

    fn matches(&self, request: &Request) -> Result<Vec<Match>, Error> {
        match self.request(request)? {
            Reply::Matches(matches) => Ok(matches),
            _ => Err(mismatched_reply()),
        }
    }

    fn request(&self, request: &Request) -> Result<Reply, Error> {
        let deadline = Instant::now() + self.timeout;
        let mut crashes = 0;
        let mut launches = 0;
        loop {
            match self.try_request(request, deadline) {
                Ok(Reply::Failure(Failure::Version { program })) if program < VERSION => {}
                Ok(Reply::Failure(failure)) => return Err(Error::Program(failure)),
                Ok(reply) => return Ok(reply),
                Err(Stumble::Fatal(error)) => return Err(error),
                Err(Stumble::Closed) if launches < MAX_LAUNCHES => {
                    if self.launch_program()? == Launch::AfterCrash {
                        launches += 1;
                    }
                }
                Err(Stumble::Closed) => {
                    return Err(Error::Stopped("ele não consegue ficar aberto".into()));
                }
                Err(Stumble::Crashed) if crashes < MAX_CRASHES => crashes += 1,
                Err(Stumble::Crashed) => {
                    return Err(Error::Stopped(
                        "ele cai sempre que recebe este pedido".into(),
                    ));
                }
            }
            if Instant::now() >= deadline {
                return Err(Error::Timeout);
            }
            thread::sleep(BETWEEN_ATTEMPTS);
        }
    }

    fn try_request(&self, request: &Request, deadline: Instant) -> Result<Reply, Stumble> {
        let stream = address::candidates(&self.library)
            .map_err(|cause| Stumble::Fatal(Error::file(&self.library)(cause)))?
            .into_iter()
            .find_map(|address| UnixStream::connect(address).ok())
            .ok_or(Stumble::Closed)?;
        let mut chat = Chat::new(stream, deadline);
        chat.send(request)?;
        match chat.receive()? {
            Received::Understood(reply) => Ok(reply),
            Received::OtherVersion(program) => Ok(Reply::Failure(Failure::Version { program })),
        }
    }

    fn launch_program(&self) -> Result<Launch, Error> {
        let mut running = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        let mut launch = Launch::Clean;
        if let Some(child) = running.as_mut() {
            match child.try_wait().map_err(Error::file(&self.program))? {
                None => return Ok(launch),
                Some(output) if output.code() == Some(EXIT_NOT_OPENED.into()) => {
                    let reason = last_words(child);
                    *running = None;
                    return Err(Error::Stopped(reason));
                }
                Some(output) if !output.success() => launch = Launch::AfterCrash,
                Some(_) => {}
            }
        }
        let child = Command::new(&self.program)
            .arg(&self.library)
            .arg(&self.model)
            .arg(self.idle_timeout.as_millis().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(Error::file(&self.program))?;
        *running = Some(child);
        Ok(launch)
    }
}

impl From<std::io::Error> for Stumble {
    fn from(cause: std::io::Error) -> Self {
        match cause.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => Self::Fatal(Error::Timeout),
            ErrorKind::UnexpectedEof
            | ErrorKind::BrokenPipe
            | ErrorKind::ConnectionReset
            | ErrorKind::NotConnected => Self::Crashed,
            _ => Self::Fatal(Error::Connection(cause)),
        }
    }
}

fn split_into_parts(new_items: &[NewItem]) -> Vec<&[NewItem]> {
    let mut parts = Vec::new();
    let mut rest = new_items;
    while !rest.is_empty() {
        let mut bytes = 0;
        let fitting = rest
            .iter()
            .take(ITEMS_PER_REQUEST)
            .take_while(|new_item| {
                bytes += size(&new_item.content);
                bytes <= BYTES_PER_REQUEST
            })
            .count();
        let (part, after) = rest.split_at(fitting.max(1));
        parts.push(part);
        rest = after;
    }
    parts
}

fn size(content: &Content) -> usize {
    match content {
        Content::Image(path) => path.as_os_str().len(),
        Content::Text { title, text } => text.len() + title.as_ref().map_or(0, String::len),
        Content::Document { title, text, file } => {
            text.len() + title.as_ref().map_or(0, String::len) + file.as_os_str().len()
        }
    }
}

fn next_to_this_program() -> PathBuf {
    std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
        .map_or_else(
            || PathBuf::from(PROGRAM_NAME),
            |folder| folder.join(PROGRAM_NAME),
        )
}

fn last_words(child: &mut Child) -> String {
    let mut reason = String::new();
    if let Some(errors) = child.stderr.as_mut() {
        let _no_reason = errors.read_to_string(&mut reason);
    }
    reason.trim().to_owned()
}

fn mismatched_reply() -> Error {
    Error::Program(Failure::Request(
        "a resposta não combina com o pedido".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new(bytes: usize) -> NewItem {
        NewItem {
            item: [0; 16].into(),
            content: Content::Text {
                title: None,
                text: "a".repeat(bytes),
            },
        }
    }

    fn parts(sizes: &[usize]) -> Vec<usize> {
        let new_items: Vec<_> = sizes.iter().copied().map(new).collect();
        split_into_parts(&new_items)
            .into_iter()
            .map(<[NewItem]>::len)
            .collect()
    }

    #[test]
    fn many_items_become_small_requests_without_losing_any() {
        assert_eq!(parts(&[1; 1200]), [500, 500, 200]);
        assert_eq!(parts(&[]), [0_usize; 0]);
    }

    #[test]
    fn a_huge_text_goes_alone() {
        assert_eq!(parts(&[1, BYTES_PER_REQUEST + 1, 1, 1]), [1, 1, 2]);
    }
}
