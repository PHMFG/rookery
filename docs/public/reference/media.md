The names and types of `rookery::media`, taken from the code. The `media.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
pub struct AudioView { .. }
impl Focusable for AudioView {}
impl AudioView {
    pub fn new(name: impl Into<SharedString>, player: Entity<Player>, cx: &mut Context<Self>) -> Self;
    pub fn cover<E: IntoElement>(mut self, cover: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self;
}

pub struct PlaybackBar { .. }
impl PlaybackBar {
    pub fn new(player: Entity<Player>, cx: &mut Context<Self>) -> Self;
}

pub struct Player { .. }
impl EventEmitter<PlayerEvent> for Player {}
impl Player {
    pub fn new(_cx: &mut Context<Self>) -> Self;
    pub fn open(&mut self, path: impl Into<PathBuf>, cx: &mut Context<Self>);
    pub fn close(&mut self, cx: &mut Context<Self>);
    pub fn play(&mut self, cx: &mut Context<Self>);
    pub fn pause(&mut self, cx: &mut Context<Self>);
    pub fn toggle(&mut self, cx: &mut Context<Self>);
    pub fn seek(&mut self, to: Duration, precision: Precision, cx: &mut Context<Self>);
    pub fn scrub(&mut self, to: Duration, cx: &mut Context<Self>);
    pub fn set_muted(&mut self, muted: bool, cx: &mut Context<Self>);
    pub fn is_muted(&self) -> bool;
    pub fn is_open(&self) -> bool;
    pub fn is_playing(&self) -> bool;
    pub fn failure(&self) -> Option<SharedString>;
    pub fn position(&self) -> Duration;
    pub fn duration(&self) -> Duration;
    pub fn dimensions(&self) -> Option<(u32, u32)>;
    pub fn has_sound(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerEvent {
    Opened,
    Ended,
    Failed(SharedString),
}

pub struct VideoView { .. }
impl Focusable for VideoView {}
impl VideoView {
    pub fn new(name: impl Into<SharedString>, player: Entity<Player>, cx: &mut Context<Self>) -> Self;
    pub fn placeholder<E: IntoElement>(mut self, placeholder: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self;
    pub fn with_background(mut self, background: fn(&Theme) -> Color) -> Self;
}
```
