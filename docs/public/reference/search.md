The names and types of `rookery::search`, taken from the code. The `search.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub source: String,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchReason {
    Name,
    Tag(String),
    Note,
    Annotation,
    Content,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedSearch {
    pub filters: Vec<Filter>,
    pub words: Vec<Rule>,
    pub phrase: String,
    pub place: Place,
    pub notices: Vec<SearchNotice>,
}
impl ParsedSearch {
    pub fn filters_only(&self) -> Query;
    pub fn with_words(&self) -> Query;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Image(PathBuf),
    Text {
        title: String,
        text: String,
        file: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    pub mode: SearchMode,
    pub sort: SortOrder,
    pub limit: usize,
    pub similar: f32,
    pub weak_similarity: f32,
}
impl Default for Search {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchMatch {
    pub entry: ItemEntry,
    pub similarity: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchMode {
    Text,
    Meaning,
    #[default]
    Everything,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchNotice {
    pub source: String,
    pub hint: &'static str,
}

#[derive(Debug, Default)]
pub struct SearchResults {
    pub matches: Vec<SearchMatch>,
    pub less_similar: Vec<SearchMatch>,
    pub semantic_unavailable: Option<Unavailable>,
}

pub trait SemanticIndex {
    fn search(&self, phrase: &str, limit: usize, among: Option<&[ItemId]>) -> Result<Vec<SimilarItem>, Unavailable>;
    fn similar(&self, with: &ToRead, limit: usize) -> Result<Vec<SimilarItem>, Unavailable>;
    fn missing(&self, items: &[ItemId]) -> Result<Vec<ItemId>, Unavailable>;
    fn store(&self, new_items: &[ToRead]) -> Result<(), Unavailable>;
    fn forget(&self, items: &[ItemId]) -> Result<(), Unavailable>;
    fn forget_description(&self, items: &[ItemId]) -> Result<(), Unavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimilarItem {
    pub item: ItemId,
    pub similarity: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToRead {
    pub item: ItemId,
    pub reading: Reading,
}

impl From<Error> for Unavailable {}
#[derive(Debug)]
pub enum Unavailable {
    ModelMissing,
    Stopped(String),
    Library(Error),
}
impl From<Error> for Unavailable {}
impl fmt::Display for Unavailable {}

pub fn bring_up_to_date(reader: &Reader, index: &impl SemanticIndex, since: Option<u64>) -> Result<u64, Unavailable>;

pub fn match_reason(details: &ItemDetails, parsed: &ParsedSearch) -> MatchReason;

pub fn parse(source: &str, folders: &[Folder]) -> Result<ParsedSearch, Error>;

pub fn search(reader: &Reader, index: &impl SemanticIndex, parsed: &ParsedSearch, options: &Search) -> Result<SearchResults, Error>;

pub fn similar(reader: &Reader, index: &impl SemanticIndex, item: ItemId, options: &Search) -> Result<SearchResults, Unavailable>;
```
