use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{Failure, ItemKey, Vector};

pub(crate) const VERSION: u32 = 2;
const MAX_MESSAGE: u32 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Content {
    Image(PathBuf),
    Text {
        title: Option<String>,
        text: String,
    },
    Document {
        title: Option<String>,
        text: String,
        file: PathBuf,
    },
}

#[cfg(feature = "program")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Part {
    Appearance,
    Description,
}

#[cfg(feature = "program")]
impl Part {
    pub const ALL: [Self; 2] = [Self::Appearance, Self::Description];

    pub const fn code(self) -> u8 {
        match self {
            Self::Appearance => 0,
            Self::Description => 1,
        }
    }

    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Appearance,
            _ => Self::Description,
        }
    }
}

#[cfg(feature = "program")]
impl Content {
    pub(crate) const fn part(&self) -> Part {
        match self {
            Self::Image(_) => Part::Appearance,
            Self::Text { .. } | Self::Document { .. } => Part::Description,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewItem {
    pub item: ItemKey,
    pub content: Content,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Candidates {
    All,
    Only(Vec<ItemKey>),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Match {
    pub item: ItemKey,
    pub similarity: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagedItem {
    pub item: ItemKey,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStatus {
    pub ready: usize,
    pub queued: usize,
    pub damaged: Vec<DamagedItem>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Request {
    WarmUp,
    EmbedPhrase(String),
    EmbedContent(Content),
    ReadStored(ItemKey),
    Search {
        phrase: String,
        limit: usize,
        candidates: Candidates,
    },
    Nearest {
        vector: Vector,
        limit: usize,
        candidates: Candidates,
    },
    Index(Vec<NewItem>),
    Forget(Vec<ItemKey>),
    ForgetDescription(Vec<ItemKey>),
    Missing(Vec<ItemKey>),
    IndexStatus,
    VerifyModel,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Reply {
    Done,
    Vector(Vector),
    Stored(Option<Vector>),
    Matches(Vec<Match>),
    Items(Vec<ItemKey>),
    IndexStatus(IndexStatus),
    Failure(Failure),
}

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    version: u32,
    body: T,
}

#[derive(Deserialize)]
struct VersionOnly {
    version: u32,
}

pub(crate) enum Received<T> {
    Understood(T),
    OtherVersion(u32),
}

pub(crate) struct Chat {
    stream: UnixStream,
    deadline: Instant,
}

impl Chat {
    pub const fn new(stream: UnixStream, deadline: Instant) -> Self {
        Self { stream, deadline }
    }

    #[cfg(feature = "program")]
    pub const fn extend_deadline(&mut self, deadline: Instant) {
        self.deadline = deadline;
    }

    pub fn send(&mut self, body: &impl Serialize) -> io::Result<()> {
        self.send_with_version(VERSION, body)
    }

    fn send_with_version(&mut self, version: u32, body: &impl Serialize) -> io::Result<()> {
        let mut message = vec![0; size_of::<u32>()];
        serde_json::to_writer(&mut message, &Envelope { version, body })?;
        let size = u32::try_from(message.len() - size_of::<u32>())
            .ok()
            .filter(|size| *size <= MAX_MESSAGE)
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "the message is too large"))?;
        message[..size_of::<u32>()].copy_from_slice(&size.to_le_bytes());
        self.write_all(&message)
    }

    pub fn receive<T: DeserializeOwned>(&mut self) -> io::Result<Received<T>> {
        let mut size = [0; size_of::<u32>()];
        self.read_exact(&mut size)?;
        let size = u32::from_le_bytes(size);
        if size > MAX_MESSAGE {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "the message is too large",
            ));
        }
        let mut message = Vec::new();
        Read::by_ref(self)
            .take(u64::from(size))
            .read_to_end(&mut message)?;
        if message.len() < size as usize {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let VersionOnly { version } = serde_json::from_slice(&message)?;
        if version != VERSION {
            return Ok(Received::OtherVersion(version));
        }
        let Envelope { body, .. } = serde_json::from_slice(&message)?;
        Ok(Received::Understood(body))
    }

    fn time_left(&self) -> io::Result<Duration> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        Ok(left)
    }
}

impl Read for Chat {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        allow_closed(self.stream.set_read_timeout(Some(self.time_left()?)))?;
        self.stream.read(buffer)
    }
}

impl Write for Chat {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        allow_closed(self.stream.set_write_timeout(Some(self.time_left()?)))?;
        self.stream.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

fn allow_closed(outcome: io::Result<()>) -> io::Result<()> {
    match outcome {
        Err(cause) if cause.kind() == ErrorKind::InvalidInput => Ok(()),
        outcome => outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn pair(timeout: Duration) -> (Chat, Chat) {
        let (one, other) = UnixStream::pair().expect("the system creates a socket pair");
        let deadline = Instant::now() + timeout;
        (Chat::new(one, deadline), Chat::new(other, deadline))
    }

    #[test]
    fn a_message_arrives_intact_even_if_the_sender_already_closed() {
        let (mut one, mut other) = pair(TIMEOUT);
        let request = Request::EmbedPhrase("cats on the café sofa".into());
        one.send(&request).unwrap();
        drop(one);
        let Received::Understood(received) = other.receive::<Request>().unwrap() else {
            unreachable!("both ends use the same version");
        };
        assert_eq!(received, request);
    }

    #[test]
    fn a_different_version_is_reported_without_reading_the_body() {
        let (mut one, mut other) = pair(TIMEOUT);
        one.send_with_version(9, &"a body this version does not know")
            .unwrap();
        assert!(matches!(
            other.receive::<Request>().unwrap(),
            Received::OtherVersion(9)
        ));
    }

    #[test]
    fn an_absurd_size_is_rejected_without_reserving_memory() {
        let (mut one, mut other) = pair(TIMEOUT);
        one.write_all(&u32::MAX.to_le_bytes()).unwrap();
        let error = other.receive::<Request>().err().unwrap();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn silence_ends_at_the_deadline() {
        let (_one, mut other) = pair(Duration::from_millis(50));
        let error = other.receive::<Request>().err().unwrap();
        assert!(matches!(
            error.kind(),
            ErrorKind::WouldBlock | ErrorKind::TimedOut
        ));
    }
}
