The names and types of `rookery::preview`, taken from the code. The `preview.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Debug)]
pub struct Drawing {
    pub image: DynamicImage,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview,
    Damaged(String),
}
impl fmt::Display for Failure {}

pub struct Model { .. }
impl Model {
    pub fn open(path: &Path, wanted: impl Fn() -> bool) -> Result<Self, Failure>;
    pub fn draw(&self, side: u32) -> Result<RgbaImage, Failure>;
    pub fn triangle_count(&self) -> usize;
}

pub fn open(path: &Path, side: u32) -> Result<Drawing, Failure>;
```
