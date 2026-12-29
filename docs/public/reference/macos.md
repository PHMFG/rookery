The names and types of `rookery_macos`, taken from the code. The `macos.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct Block<T: Plain> { .. }
impl<T: Plain> Block<T> {
    pub fn zeroed(length: usize) -> Option<Self>;
}

pub type CameraRow = [f32; 4];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview(String),
    NotDrawable(String),
    TimedOut,
}
impl fmt::Display for Failure {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelCamera {
    pub place: [CameraRow; 3],
    pub turn: [CameraRow; 3],
}

#[derive(Clone, Debug)]
pub struct ModelFrame(CFRetained<CVPixelBuffer>);
impl ModelFrame {
    pub fn dimensions(&self) -> (u32, u32);
    pub fn to_bitmap(&self) -> Option<Bitmap>;
}

pub struct ModelMesh<'a> {
    pub vertices: Arc<Block<ModelVertex>>,
    pub triangles: Arc<Block<[u32; 3]>>,
    pub parts: Vec<ModelPart>,
    pub textures: Vec<Option<&'a [u8]>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelPart {
    pub triangles: Range<usize>,
    pub color: [f32; 4],
    pub texture: Option<usize>,
    pub hole_below: Option<f32>,
}

pub struct ModelRenderer { .. }
impl ModelRenderer {
    pub fn prepare() -> Result<(), Failure>;
    pub fn new(mesh: &ModelMesh, size: (u32, u32), wanted: impl Fn() -> bool) -> Result<Self, Failure>;
    pub fn resize(&mut self, size: (u32, u32)) -> Result<bool, Failure>;
    pub fn frame(&mut self, camera: ModelCamera, background: [u8; 3]) -> Option<ModelFrame>;
    pub fn finished_frame(&mut self, camera: ModelCamera, background: [u8; 3]) -> Result<ModelFrame, Failure>;
    pub fn is_drawing(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 3],
}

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
