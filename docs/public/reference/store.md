The names and types of `rookery::store`, taken from the code. The `store.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    New(ItemId),
    Duplicate(ItemId),
}
impl Added {
    pub const fn item(self) -> ItemId;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    pub id: AnnotationId,
    pub point: Spot,
    pub text: String,
    pub created_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AnnotationId(Uuid);
impl AnnotationId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn from_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for AnnotationId {}
impl FromStr for AnnotationId {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppVisit {
    pub app: String,
    pub format: u32,
    pub seen_at: i64,
    pub can_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author { .. }
impl Author {
    pub fn screen(app: impl Into<String>) -> Self;
    pub fn terminal(app: impl Into<String>) -> Self;
    pub fn maintenance(app: impl Into<String>) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub number: u64,
    pub item: Option<ItemId>,
    pub kind: ChangeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Trashed,
    Restored,
    Changed,
    Organized,
    Deleted,
    Replaced,
    RolledBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Screen,
    Terminal,
    Maintenance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckDepth {
    Quick,
    Full,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub problems: Vec<Problem>,
    pub items: usize,
    pub originals: usize,
    pub bytes: u64,
}
impl CheckReport {
    pub const fn is_ok(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanupSummary {
    pub items: usize,
    pub in_use: usize,
    pub originals: usize,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Combine {
    #[serde(rename = "todas")]
    #[default]
    All,
    #[serde(rename = "qualquer")]
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Condition {
    #[serde(rename = "inteiro")]
    Intact,
    #[serde(rename = "sem_previa")]
    NoPreview,
    #[serde(rename = "danificado")]
    Damaged,
    #[serde(rename = "sumiu")]
    Missing,
    #[serde(rename = "alterado")]
    Altered,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopySummary {
    pub originals: usize,
    pub bytes: u64,
    pub missing: usize,
    pub altered: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatabaseBackup {
    pub path: PathBuf,
    pub created_at: i64,
    pub items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicates {
    pub similarity: Similarity,
    pub items: Vec<ItemEntry>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Effect {
    #[default]
    Apply,
    DryRun,
}

#[derive(Debug)]
pub enum Error {
    Database(rusqlite::Error),
    File { path: PathBuf, cause: io::Error },
    AppTooOld { library: u32, app: u32 },
    OutdatedFormat { library: u32 },
    LibraryNotFound { path: PathBuf },
    LostDatabase { path: PathBuf },
    BackupInsideLibrary,
    UnreadableBackup { path: PathBuf },
    FolderNotEmpty { path: PathBuf },
    LibraryInUse,
    DiskFull { missing: u64 },
    MissingOriginal,
    ItemNotFound,
    FolderNotFound,
    TagNotFound,
    AnnotationNotFound,
    FolderInsideItself,
    EmptyName,
    EmptyAnnotation,
    ChangedSince,
    NothingToUndo,
    UnreadableQuery(serde_json::Error),
}
impl From<rusqlite::Error> for Error {}
impl Error {
    pub fn what_happened(&self) -> String;
    pub const fn next_step(&self) -> &'static str;
}
impl fmt::Display for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileKind {
    #[serde(rename = "outro")]
    Other,
    #[serde(rename = "imagem")]
    Image,
    Video,
    Audio,
    #[serde(rename = "fonte")]
    Font,
    #[serde(rename = "modelo3d")]
    Model3d,
    #[serde(rename = "documento")]
    Document,
}
impl FileKind {
    pub fn from_extension(extension: &str) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fingerprint([u8; 32]);
impl fmt::Display for Fingerprint {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub parent: Option<FolderId>,
    pub name: String,
    pub items: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FolderId(Uuid);
impl FolderId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn from_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for FolderId {}
impl FromStr for FolderId {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub current: u32,
    pub minimum: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDetails {
    pub id: ItemId,
    pub sequence: Sequence,
    pub name: String,
    pub note: String,
    pub rating: Rating,
    pub source_url: String,
    pub kind: FileKind,
    pub format: String,
    pub condition: Condition,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub colors: Vec<Tone>,
    pub added_at: i64,
    pub added_by: String,
    pub trashed_at: Option<i64>,
    pub original: PathBuf,
    pub tags: Vec<String>,
    pub folders: Vec<FolderId>,
    pub usages: Vec<Usage>,
    pub annotations: Vec<Annotation>,
    pub versions: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemEntry {
    pub sequence: Sequence,
    pub width: u16,
    pub height: u16,
    pub color: [u8; 3],
    pub kind: FileKind,
    pub condition: Condition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(Uuid);
impl ItemId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn from_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for ItemId {}
impl FromStr for ItemId {}

impl Library {
    pub fn create_annotation(&mut self, item: ItemId, point: Spot, text: &str) -> Result<AnnotationId, Error>;
    pub fn edit_annotation(&mut self, annotation: AnnotationId, text: &str) -> Result<(), Error>;
    pub fn move_annotation(&mut self, annotation: AnnotationId, point: Spot) -> Result<(), Error>;
    pub fn delete_annotation(&mut self, annotation: AnnotationId) -> Result<(), Error>;
}
impl Library {
    pub fn set_data(&mut self, key: &str, value: &[u8]) -> Result<(), Error>;
    pub fn delete_data(&mut self, key: &str) -> Result<(), Error>;
    pub fn set_usages(&mut self, document: &str, items: &[ItemId]) -> Result<(), Error>;
    pub fn app_folder(&self) -> Result<PathBuf, Error>;
}
impl Library {
    pub fn back_up_today(&self) -> Result<Option<PathBuf>, Error>;
    pub fn back_up_to(&self, destination: &Path, progress: ProgressFn<'_>) -> Result<CopySummary, Error>;
}
impl Library {
    pub fn empty_trash(&mut self, retention: Duration) -> Result<CleanupSummary, Error>;
}
impl Library {
    pub fn prepare_duplicates(&mut self, progress: ProgressFn<'_>) -> Result<usize, Error>;
    pub fn merge_duplicates(&mut self, kept: ItemId, duplicates: &[ItemId]) -> Result<(), Error>;
}
impl Library {
    pub fn with_effect(mut self, effect: Effect) -> Self;
}
pub struct Library { .. }
impl Library {
    pub fn open(folder: impl Into<PathBuf>, author: Author) -> Result<Self, Error>;
    pub fn open_or_create(folder: impl Into<PathBuf>, author: Author) -> Result<Self, Error>;
    pub fn folder(&self) -> &Path;
    pub fn reader(&self) -> Result<Reader, Error>;
    pub fn prepare(folder: &Path, source: &Path) -> Result<PreparedFile, Error>;
    pub fn add(&mut self, source: &Path) -> Result<Added, Error>;
    pub fn add_prepared<'a>(&mut self, prepared_files: impl IntoIterator<Item = &'a PreparedFile>) -> Result<Vec<Added>, Error>;
    pub fn move_to_trash(&mut self, items: &[ItemId]) -> Result<(), Error>;
    pub fn restore_from_trash(&mut self, items: &[ItemId]) -> Result<(), Error>;
    pub fn original_path(&self, item: ItemId) -> Result<PathBuf, Error>;
    pub const fn id(&self) -> LibraryId;
}
impl Library {
    pub fn rename(&mut self, item: ItemId, name: &str) -> Result<(), Error>;
    pub fn rename_many(&mut self, names: &[(ItemId, impl AsRef<str>)]) -> Result<(), Error>;
    pub fn set_note(&mut self, item: ItemId, note: &str) -> Result<(), Error>;
    pub fn set_rating(&mut self, items: &[ItemId], rating: Rating) -> Result<(), Error>;
    pub fn set_source_url(&mut self, item: ItemId, source_url: &str) -> Result<(), Error>;
    pub fn replace_content(&mut self, item: ItemId, new: &PreparedFile) -> Result<(), Error>;
    pub fn add_tags(&mut self, items: &[ItemId], tags: &[&str]) -> Result<(), Error>;
    pub fn remove_tag(&mut self, items: &[ItemId], tag: &str) -> Result<(), Error>;
    pub fn rename_tag(&mut self, old: &str, new: &str) -> Result<(), Error>;
    pub fn create_folder(&mut self, name: &str, parent: Option<FolderId>) -> Result<FolderId, Error>;
    pub fn rename_folder(&mut self, folder: FolderId, name: &str) -> Result<(), Error>;
    pub fn move_folder(&mut self, folder: FolderId, parent: Option<FolderId>) -> Result<(), Error>;
    pub fn delete_folder(&mut self, folder: FolderId) -> Result<(), Error>;
    pub fn restore_folder(&mut self, folder: FolderId) -> Result<(), Error>;
    pub fn add_to_folder(&mut self, items: &[ItemId], folder: FolderId) -> Result<(), Error>;
    pub fn remove_from_folder(&mut self, items: &[ItemId], folder: FolderId) -> Result<(), Error>;
    pub fn save_query(&mut self, name: &str, query: &Query) -> Result<QueryId, Error>;
    pub fn delete_query(&mut self, query: QueryId) -> Result<(), Error>;
}
impl Library {
    pub fn rebuild_thumbnails(&mut self, scope: ThumbnailScope, progress: ProgressFn<'_>) -> Result<usize, Error>;
    pub fn rebuild_text_index(&mut self) -> Result<usize, Error>;
}
impl Library {
    pub fn undo(&mut self) -> Result<OperationKind, Error>;
    pub fn redo(&mut self) -> Result<OperationKind, Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LibraryId(Uuid);
impl LibraryId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn from_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for LibraryId {}
impl FromStr for LibraryId {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryLocation {
    pub library: LibraryId,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names { .. }
impl Names {
    pub fn total(&self) -> usize;
    pub fn name(&self, index: usize) -> &str;
    pub fn format(&self, index: usize) -> &str;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub number: u64,
    pub app: String,
    pub channel: Channel,
    pub kind: OperationKind,
    pub at: i64,
    pub undone: bool,
    pub items: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    Add,
    MoveToTrash,
    RestoreFromTrash,
    Rename,
    SetNote,
    SetRating,
    ReplaceContent,
    AddTags,
    RemoveTag,
    RenameTag,
    CreateFolder,
    EditFolder,
    DeleteFolder,
    RestoreFolder,
    AddToFolder,
    RemoveFromFolder,
    SaveQuery,
    DeleteQuery,
    Repair,
    Merge,
    CreateAnnotation,
    EditAnnotation,
    DeleteAnnotation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub start: i64,
    pub end: i64,
}
impl Period {
    pub fn parse(written: &str) -> Result<Option<Self>, Error>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    #[serde(rename = "biblioteca")]
    #[default]
    Library,
    #[serde(rename = "lixeira")]
    Trash,
}

#[derive(Debug)]
pub struct PreparedFile { .. }
impl PreparedFile {
    pub const fn has_thumbnail(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    DamagedDatabase,
    RestartedEmpty {
        backup: DatabaseBackup,
    },
    OutdatedFormat {
        version: u32,
    },
    MissingOriginal {
        fingerprint: Fingerprint,
        items: usize,
        marked: bool,
    },
    AlteredOriginal {
        fingerprint: Fingerprint,
        items: usize,
        marked: bool,
    },
    ReturnedOriginal {
        fingerprint: Fingerprint,
    },
    UnregisteredFile {
        path: PathBuf,
        bytes: u64,
    },
    AbandonedImport {
        path: PathBuf,
    },
    DamagedThumbnails,
    MissingThumbnail {
        fingerprint: Fingerprint,
    },
    OrphanThumbnail {
        fingerprint: Fingerprint,
    },
    StaleTextIndex,
}
impl Problem {
    pub const fn is_repairable(&self) -> bool;
}

pub type ProgressFn<'a> = &'a (dyn Fn(usize, usize) + Sync);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub rules: Vec<Rule>,
    pub combine: Combine,
    pub place: Place,
    pub sort: SortOrder,
}
impl Query {
    pub fn with(mut self, rule: Rule) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct QueryId(Uuid);
impl QueryId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn from_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for QueryId {}
impl FromStr for QueryId {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Rating(u8);
impl TryFrom<u8> for Rating {}
impl Rating {
    pub const NONE: Self = Self(0);
    pub const MAX: Self = Self(5);
    pub const fn new(stars: u8) -> Option<Self>;
    pub const fn stars(self) -> u8;
}

impl Reader {
    pub fn annotations(&self, item: ItemId) -> Result<Vec<Annotation>, Error>;
}
impl Reader {
    pub fn backup_from_another_library(&self) -> Result<Option<DatabaseBackup>, Error>;
}
impl Reader {
    pub fn duplicates(&self) -> Result<Vec<Duplicates>, Error>;
}
impl Reader {
    pub fn names(&self, items: impl IntoIterator<Item = Sequence>) -> Result<Names, Error>;
    pub fn find_with_names(&self, query: &Query) -> Result<(Vec<ItemEntry>, Names), Error>;
}
pub struct Reader { .. }
impl Reader {
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, Error>;
    pub fn folder(&self) -> &Path;
    pub fn id(&self) -> Result<LibraryId, Error>;
    pub fn watcher(&self) -> Result<Watcher, Error>;
    pub fn total(&self) -> Result<usize, Error>;
    pub fn count(&self, query: &Query) -> Result<usize, Error>;
    pub fn find(&self, query: &Query) -> Result<Vec<ItemEntry>, Error>;
    pub fn for_each(&self, query: &Query, receive: impl FnMut(ItemEntry)) -> Result<(), Error>;
    pub fn item_ids(&self, query: &Query) -> Result<Vec<ItemId>, Error>;
    pub fn entry(&self, item: ItemId) -> Result<Option<ItemEntry>, Error>;
    pub fn entries_for(&self, items: &[ItemId]) -> Result<Vec<(ItemId, ItemEntry)>, Error>;
    pub fn thumbnail(&self, sequence: Sequence) -> Result<Option<Vec<u8>>, Error>;
    pub fn item_id(&self, sequence: Sequence) -> Result<ItemId, Error>;
    pub fn original_path(&self, item: ItemId) -> Result<PathBuf, Error>;
    pub fn details(&self, item: ItemId) -> Result<ItemDetails, Error>;
    pub fn usages(&self, item: ItemId) -> Result<Vec<Usage>, Error>;
    pub fn folders(&self) -> Result<Vec<Folder>, Error>;
    pub fn find_folder(&self, name: &str, parent: Option<FolderId>) -> Result<Option<FolderId>, Error>;
    pub fn tags(&self) -> Result<Vec<Tag>, Error>;
    pub fn saved_queries(&self) -> Result<Vec<SavedQuery>, Error>;
    pub fn data(&self, app: &str, key: &str) -> Result<Option<Vec<u8>>, Error>;
    pub fn history(&self, limit: usize) -> Result<Vec<Operation>, Error>;
    pub fn changes_since(&self, number: u64) -> Result<Vec<Change>, Error>;
    pub fn last_change(&self) -> Result<u64, Error>;
}
impl Reader {
    pub fn summary(&self) -> Result<Summary, Error>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recovery {
    Backup(DatabaseBackup),
    EmptyBackup(PathBuf),
    NewDatabase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairReport {
    pub check: CheckReport,
    pub backup: Option<PathBuf>,
    pub recovery: Option<Recovery>,
    pub set_aside_thumbnails: Option<PathBuf>,
    pub rescued_thumbnails: Option<RescuedThumbnails>,
    pub remaining: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RescuedThumbnails {
    pub folder: PathBuf,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    #[serde(rename = "texto")]
    Text(String),
    #[serde(rename = "frase")]
    Phrase(String),
    #[serde(rename = "tipo")]
    FileKind(FileKind),
    #[serde(rename = "formato")]
    Format(String),
    #[serde(rename = "etiqueta")]
    Tag(String),
    #[serde(rename = "etiqueta_sem_acento")]
    TagIgnoringAccents(String),
    #[serde(rename = "sem_etiqueta")]
    Untagged,
    #[serde(rename = "pasta")]
    Folder(FolderId),
    #[serde(rename = "sem_pasta")]
    Unfiled,
    #[serde(rename = "avaliacao_minima")]
    MinRating(Rating),
    #[serde(rename = "perto_da_cor")]
    NearColor([u8; 3]),
    #[serde(rename = "bytes_desde")]
    BytesAtLeast(u64),
    #[serde(rename = "bytes_ate")]
    BytesAtMost(u64),
    #[serde(rename = "guardado_desde")]
    AddedSince(i64),
    #[serde(rename = "guardado_ate")]
    AddedUntil(i64),
    #[serde(rename = "nao")]
    Not(Box<Rule>),
    #[serde(rename = "todas")]
    All(Vec<Rule>),
    #[serde(rename = "alguma")]
    Any(Vec<Rule>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedQuery {
    pub id: QueryId,
    pub name: String,
    pub query: Query,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sequence(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Similarity {
    Identical,
    Similar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    #[serde(rename = "mais_novos")]
    #[default]
    Newest,
    #[serde(rename = "mais_antigos")]
    Oldest,
    #[serde(rename = "nome")]
    Name,
    #[serde(rename = "maiores")]
    Largest,
    #[serde(rename = "melhor_avaliados")]
    TopRated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spot { .. }
impl Spot {
    pub fn new(x: f32, y: f32) -> Option<Self>;
    pub fn x(self) -> f32;
    pub fn y(self) -> f32;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub format: Format,
    pub items: usize,
    pub trashed: usize,
    pub folders: usize,
    pub tags: usize,
    pub originals: usize,
    pub bytes: u64,
    pub database_bytes: u64,
    pub thumbnail_bytes: u64,
    pub by_kind: Vec<(FileKind, usize)>,
    pub apps: Vec<AppVisit>,
}

pub const THUMBNAIL_SIZE: u32 = 256;

pub const TRASH_RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
    pub items: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TagId(Uuid);
impl TagId {
    pub const fn bytes(self) -> [u8; 16];
    pub const fn from_bytes(bytes: [u8; 16]) -> Self;
}
impl fmt::Display for TagId {}
impl FromStr for TagId {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbnailScope {
    Missing,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub color: [u8; 3],
    pub share: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub app: String,
    pub document: String,
}

pub struct UserSettings { .. }
impl UserSettings {
    pub fn for_user() -> Option<Self>;
    pub fn at(folder: impl Into<PathBuf>) -> Self;
    pub fn library(&self) -> Option<LibraryLocation>;
    pub fn remember(&self, library: LibraryId, path: &Path) -> Result<(), Error>;
}

pub struct Watcher { .. }
impl Watcher {
    pub fn wait(&mut self, limit: Duration) -> Result<bool, Error>;
}

pub fn check(folder: &Path, depth: CheckDepth, progress: ProgressFn<'_>) -> Result<CheckReport, Error>;

pub fn fold_text(text: &str) -> String;

pub fn format_day(milliseconds: i64) -> Result<String, Error>;

pub fn in_parallel<T: Sync, R: Send>(list: &[T], progress: ProgressFn<'_>, run: impl Fn(&T) -> R + Sync) -> Vec<R>;

pub fn in_use(folder: &Path) -> bool;

pub fn repair(folder: &Path, author: Author, effect: Effect, progress: ProgressFn<'_>) -> Result<RepairReport, Error>;

pub fn restore(folder: &Path, backup: &Path, effect: Effect, progress: ProgressFn<'_>) -> Result<CopySummary, Error>;
```
