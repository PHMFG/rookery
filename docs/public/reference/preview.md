The names and types of `rookery::preview`, taken from the code. The `preview.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angle {
    pub yaw: f32,
    pub pitch: f32,
}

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
    pub fn from_texture(path: &Path, wanted: impl Fn() -> bool) -> Result<Self, Failure>;
    pub fn draw(&self, side: u32) -> Result<RgbaImage, Failure>;
    pub fn stand(&self) -> Result<ModelStand, Failure>;
    pub fn mesh(&self) -> ModelMesh<'_>;
    pub fn triangle_count(&self) -> usize;
}

#[derive(Clone, Debug)]
pub struct ModelStand { .. }
impl ModelStand {
    pub fn camera(&self, angle: Angle, size: (u32, u32)) -> ModelCamera;
}

pub fn open(path: &Path, side: u32) -> Result<Drawing, Failure>;
```
