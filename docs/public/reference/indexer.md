The names and types of `rookery::indexer`, taken from the code. The `indexer.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Candidates {
    #[serde(rename = "EmTudo")]
    All,
    #[serde(rename = "Entre")]
    Only(Vec<ItemKey>),
}

pub struct Client { .. }
impl Client {
    pub fn new(library: impl Into<PathBuf>, model: impl Into<PathBuf>) -> Self;
    pub fn with_program(mut self, program: impl Into<PathBuf>) -> Self;
    pub fn warm_up(&self) -> Result<(), Error>;
    pub fn phrase_vector(&self, phrase: &str) -> Result<Vector, Error>;
    pub fn content_vector(&self, content: Content) -> Result<Vector, Error>;
    pub fn stored_vector(&self, item: ItemKey) -> Result<Option<Vector>, Error>;
    pub fn search(&self, phrase: &str, limit: usize, candidates: Candidates) -> Result<Vec<Match>, Error>;
    pub fn nearest(&self, vector: Vector, limit: usize, candidates: Candidates) -> Result<Vec<Match>, Error>;
    pub fn index(&self, new_items: &[NewItem]) -> Result<(), Error>;
    pub fn forget(&self, items: &[ItemKey]) -> Result<(), Error>;
    pub fn forget_description(&self, items: &[ItemKey]) -> Result<(), Error>;
    pub fn missing(&self, items: &[ItemKey]) -> Result<Vec<ItemKey>, Error>;
    pub fn status(&self) -> Result<IndexStatus, Error>;
    pub fn verify_model(&self) -> Result<(), Error>;
    pub const fn with_idle_timeout(mut self, idle_timeout: Duration) -> Self;
    pub const fn with_timeout(mut self, timeout: Duration) -> Self;
}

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

pub const DIMENSIONS: usize = 768;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagedItem {
    pub item: ItemKey,
    pub reason: String,
}

pub struct DecodedImage { .. }
impl DecodedImage {
    pub fn open(path: &Path) -> Result<Self, Failure>;
    pub fn colors(&self) -> &[u8];
}

pub trait Embedder {
    fn embed_phrase(&self, phrase: &str) -> Result<Vector, Failure>;
    fn embed_text(&self, title: Option<&str>, text: &str, pause: &mut dyn FnMut()) -> Result<Vector, Failure>;
    fn embed_image(&self, image: &DecodedImage, pause: &mut dyn FnMut()) -> Result<Vector, Failure>;
}

#[derive(Debug)]
pub enum Error {
    Program(Failure),
    Timeout,
    Stopped(String),
    File { path: PathBuf, cause: io::Error },
    Connection(io::Error),
}
impl fmt::Display for Error {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    #[serde(rename = "SemModelo")]
    ModelMissing,
    #[serde(rename = "Modelo")]
    Model(String),
    #[serde(rename = "Ilegivel")]
    Unreadable(String),
    #[serde(rename = "Banco")]
    Database(String),
    #[serde(rename = "Pedido")]
    Request(String),
    #[serde(rename = "Versao")]
    Version {
        #[serde(rename = "programa")]
        program: u32,
    },
}
impl fmt::Display for Failure {}
impl From<Error> for Failure {}
impl From<rusqlite::Error> for Failure {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStatus {
    pub ready: usize,
    pub queued: usize,
    pub damaged: Vec<DamagedItem>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemKey([u8; 16]);
impl ItemKey {
    pub const fn bytes(self) -> [u8; 16];
}
impl From<[u8; 16]> for ItemKey {}
impl fmt::Display for ItemKey {}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Match {
    pub item: ItemKey,
    pub similarity: f32,
}

pub struct Model { .. }
impl Model {
    pub fn open(folder: &Path) -> std::result::Result<Self, Failure>;
    pub fn without_centers(folder: &Path) -> std::result::Result<Self, Failure>;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewItem {
    pub item: ItemKey,
    pub content: Content,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Vector(Box<[i8; DIMENSIONS]>);
impl Vector {
    pub fn new(numbers: &[f32]) -> Option<Self>;
    pub fn similarity(&self, other: &Self) -> f32;
    pub fn unit(&self) -> impl Iterator<Item = f32>;
}

pub fn run_program(open: fn(&Path) -> Result<Box<dyn Embedder>, Failure>) -> ExitCode;

pub fn verify_model(folder: &Path) -> Result<(), Failure>;
```
