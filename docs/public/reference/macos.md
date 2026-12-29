The names and types of `rookery_macos`, taken from the code. The `macos.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview(String),
    TimedOut,
}
impl fmt::Display for Failure {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Photo {
    pub bitmap: Bitmap,
    pub width: u32,
    pub height: u32,
}

pub fn draw(source: &Path, destination: &Path, side: u32, timeout: Duration) -> Result<(), Failure>;

pub fn open_photo(source: &Path, side: u32, max_bytes: u64) -> Result<Photo, Failure>;

pub fn paint(source: &Path, side: u32, timeout: Duration) -> Result<Bitmap, Failure>;

pub fn pdf_text(source: &Path, max_chars: usize) -> Option<String>;
```
