The names and types of `rookery_measure`, taken from the code. The `measure.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Debug)]
pub enum Failure {
    NotPackaged(io::Error),
    Refused(String),
    Unfinished,
}
impl fmt::Display for Failure {}
impl From<io::Error> for Failure {}

pub struct Measurement { .. }
impl Measurement {
    pub fn new(name: &str) -> Self;
    pub fn time_limit(mut self, time_limit: Duration) -> Self;
    pub fn run(self, open: impl FnOnce(&mut App) + 'static, steps: impl AsyncFnOnce(&mut Probe) + 'static) -> Result<(), Failure>;
    pub fn rehearse(self, open: impl FnOnce(&mut App) + 'static, steps: impl AsyncFnOnce(&mut Probe) + 'static) -> Result<(), Failure>;
}

pub struct Probe { .. }
impl Probe {
    pub fn mosaic(&self) -> Option<Entity<Mosaic>>;
    pub fn update<R>(&mut self, change: impl FnOnce(&mut Window, &mut App) -> R) -> Option<R>;
    pub async fn rest(&self, time: Duration);
    pub async fn opening(&mut self);
    pub async fn thumbnails(&mut self);
    pub async fn scroll(&mut self, name: &str, points_per_second: f64, duration: Duration);
    pub async fn act(&mut self, name: &str, times: u32, each: Duration, mut action: impl FnMut(&mut Window, &mut App));
    pub async fn memory(&mut self, name: &str);
}
```
