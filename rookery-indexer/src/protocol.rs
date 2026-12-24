use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{Failure, ItemKey, Vector};

pub(crate) const VERSION: u32 = 1;
const MAX_MESSAGE: u32 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Content {
    #[serde(rename = "Imagem")]
    Image(PathBuf),
    #[serde(rename = "Texto")]
    Text {
        #[serde(rename = "titulo")]
        title: Option<String>,
        #[serde(rename = "texto")]
        text: String,
    },
    #[serde(rename = "Documento")]
    Document {
        #[serde(rename = "titulo")]
        title: Option<String>,
        #[serde(rename = "texto")]
        text: String,
        #[serde(rename = "arquivo")]
        file: PathBuf,
    },
}

#[cfg(feature = "programa")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Part {
    Appearance,
    Description,
}

#[cfg(feature = "programa")]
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

#[cfg(feature = "programa")]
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
    #[serde(rename = "conteudo")]
    pub content: Content,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Candidates {
    #[serde(rename = "EmTudo")]
    All,
    #[serde(rename = "Entre")]
    Only(Vec<ItemKey>),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Match {
    pub item: ItemKey,
    #[serde(rename = "semelhanca")]
    pub similarity: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagedItem {
    pub item: ItemKey,
    #[serde(rename = "motivo")]
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStatus {
    #[serde(rename = "prontos")]
    pub ready: usize,
    #[serde(rename = "na_fila")]
    pub queued: usize,
    #[serde(rename = "danificados")]
    pub damaged: Vec<DamagedItem>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Request {
    #[serde(rename = "Aquecer")]
    WarmUp,
    #[serde(rename = "LerFrase")]
    EmbedPhrase(String),
    #[serde(rename = "LerConteudo")]
    EmbedContent(Content),
    #[serde(rename = "LerGuardado")]
    ReadStored(ItemKey),
    #[serde(rename = "Pesquisar")]
    Search {
        #[serde(rename = "frase")]
        phrase: String,
        #[serde(rename = "quantos")]
        limit: usize,
        #[serde(rename = "onde")]
        candidates: Candidates,
    },
    #[serde(rename = "Proximos")]
    Nearest {
        #[serde(rename = "vetor")]
        vector: Vector,
        #[serde(rename = "quantos")]
        limit: usize,
        #[serde(rename = "onde")]
        candidates: Candidates,
    },
    #[serde(rename = "Indexar")]
    Index(Vec<NewItem>),
    #[serde(rename = "Esquecer")]
    Forget(Vec<ItemKey>),
    #[serde(rename = "EsquecerDescricao")]
    ForgetDescription(Vec<ItemKey>),
    #[serde(rename = "Faltam")]
    Missing(Vec<ItemKey>),
    #[serde(rename = "Situacao")]
    IndexStatus,
    #[serde(rename = "ConferirModelo")]
    VerifyModel,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Reply {
    #[serde(rename = "Feito")]
    Done,
    #[serde(rename = "Vetor")]
    Vector(Vector),
    #[serde(rename = "Guardado")]
    Stored(Option<Vector>),
    #[serde(rename = "Achados")]
    Matches(Vec<Match>),
    #[serde(rename = "Itens")]
    Items(Vec<ItemKey>),
    #[serde(rename = "Situacao")]
    IndexStatus(IndexStatus),
    #[serde(rename = "Falha")]
    Failure(Failure),
}

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    #[serde(rename = "versao")]
    version: u32,
    #[serde(rename = "corpo")]
    body: T,
}

#[derive(Deserialize)]
struct VersionOnly {
    #[serde(rename = "versao")]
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

    #[cfg(feature = "programa")]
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
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "a mensagem é grande demais"))?;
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
                "a mensagem é grande demais",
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
        let (one, other) = UnixStream::pair().expect("o sistema cria um par de ligações");
        let deadline = Instant::now() + timeout;
        (Chat::new(one, deadline), Chat::new(other, deadline))
    }

    #[test]
    fn a_message_arrives_intact_even_if_the_sender_already_closed() {
        let (mut one, mut other) = pair(TIMEOUT);
        let request = Request::EmbedPhrase("gatos no sofá".into());
        one.send(&request).unwrap();
        drop(one);
        let Received::Understood(received) = other.receive::<Request>().unwrap() else {
            unreachable!("as duas pontas usam a mesma versão");
        };
        assert_eq!(received, request);
    }

    #[test]
    fn a_different_version_is_reported_without_reading_the_body() {
        let (mut one, mut other) = pair(TIMEOUT);
        one.send_with_version(9, &"corpo que esta versão não conhece")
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
