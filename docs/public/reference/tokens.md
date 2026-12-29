The names and types of `rookery::tokens`, taken from the code. The `tokens.md` guide explains how to use them.

In a `trait`, a function with `{ .. }` comes ready made, and the app only writes it to get a different answer. In a `struct`, `..` says that there are fields the app cannot reach.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    pub background: Color,
    pub hover: Color,
    pub on_accent: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Backgrounds {
    pub panel: Color,
    pub inset: Color,
    pub control: Color,
    pub control_hover: Color,
    pub floating: Color,
    pub inverse: Color,
    pub veil: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Badge {
    pub background: Color,
    pub text: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Borders {
    pub subtle: Color,
    pub strong: Color,
    pub swatch: Color,
    pub panel: Option<Color>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brand {
    pub accent_light: Accent,
    pub accent_dark: Accent,
    pub text_light: Color,
    pub text_dark: Color,
    pub soft_light: Color,
    pub soft_dark: Color,
    pub chrome_light: Chrome,
    pub chrome_dark: Chrome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chrome {
    pub background: Color,
    pub text: Color,
    pub text_medium: Color,
    pub hover: Color,
    pub outline: Color,
    pub active: Color,
    pub active_count: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color { .. }
impl Color {
    pub fn contrast(self, other: Self) -> f64;
    pub const fn hex(rgb: u32) -> Self;
    pub const fn with_opacity(self, percent: u8) -> Self;
    pub const fn rgba(self) -> u32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

pub const FAMILY: &str = "Sora";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signals {
    pub error: Color,
    pub ok: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextColors {
    pub strong: Color,
    pub medium: Color,
    pub weak: Color,
    pub inverse: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub mode: ColorMode,
    pub background: Backgrounds,
    pub text: TextColors,
    pub border: Borders,
    pub badge: Badge,
    pub signal: Signals,
    pub accent: Color,
    pub accent_hover: Color,
    pub on_accent: Color,
    pub accent_text: Color,
    pub soft: Color,
    pub chrome: Chrome,
}
impl Theme {
    pub const fn new(brand: &Brand, mode: ColorMode) -> Self;
    pub const fn with_more_contrast(mut self) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub weight: u16,
    pub line_height: f32,
    pub letter_spacing: f32,
}

pub mod cell {
    pub const MOTION: f32 = 4.0;
    pub const ICON: f32 = 2.0;
}

pub mod curve {
    pub const S: Curve = new(0.5, 0.0, 0.35, 1.0);
    pub const EASE_OUT: Curve = new(0.2, 0.7, 0.3, 1.0);
    pub const EASE_IN: Curve = new(0.8, 0.0, 0.9, 0.2);
    pub const SPRING: Curve = new(0.3, 0.3, 0.3, 1.4);
    pub const SPRING_SHORT: Curve = new(0.3, 0.3, 0.3, 1.2);
}

pub mod duration {
    pub const BEAT: Duration = Duration::from_micros(33_333);
    pub const TEXT: Duration = Duration::from_millis(200);
    pub const RESPONSE: Duration = Duration::from_millis(333);
    pub const SLIDE: Duration = Duration::from_millis(400);
    pub const SWAP: Duration = Duration::from_millis(467);
    pub const NOTICE: Duration = Duration::from_millis(467);
    pub const CONTENT: Duration = Duration::from_millis(833);
    pub const CROSSING: Duration = Duration::from_millis(1200);
    pub const BRAND: Duration = Duration::from_millis(2133);
    pub const WAIT: Duration = Duration::from_millis(2800);
}

pub mod front {
    pub const SMALL: f32 = 4.0;
    pub const MEDIUM: f32 = 8.0;
    pub const WINDOW: f32 = 16.0;
}

pub mod height {
    pub const CHIP: f32 = 20.0;
    pub const CONTROL: f32 = 28.0;
    pub const CONTROL_LARGE: f32 = 36.0;
    pub const ICON: f32 = 20.0;
}

pub mod neutral {
    pub const N0: Color = Color::hex(0xFFFFFF);
    pub const N50: Color = Color::hex(0xF5F5F5);
    pub const N100: Color = Color::hex(0xEFEFEF);
    pub const N200: Color = Color::hex(0xE4E4E4);
    pub const N300: Color = Color::hex(0xBDBDBD);
    pub const N400: Color = Color::hex(0x9A9A9A);
    pub const N450: Color = Color::hex(0x8A8A8A);
    pub const N500: Color = Color::hex(0x696969);
    pub const N600: Color = Color::hex(0x545454);
    pub const N675: Color = Color::hex(0x393939);
    pub const N700: Color = Color::hex(0x333333);
    pub const N775: Color = Color::hex(0x2C2C2C);
    pub const N825: Color = Color::hex(0x222222);
    pub const N875: Color = Color::hex(0x1A1A1A);
    pub const N900: Color = Color::hex(0x131313);
    pub const N950: Color = Color::hex(0x0A0A0A);
}

pub mod radius {
    pub const CELL: f32 = 4.0;
    pub const CONTROL: f32 = 8.0;
    pub const FLOATING: f32 = 12.0;
    pub const PANEL: f32 = 16.0;
    pub const WINDOW: f32 = 24.0;
}

pub mod space {
    pub const S2: f32 = 2.0;
    pub const S4: f32 = 4.0;
    pub const S8: f32 = 8.0;
    pub const S12: f32 = 12.0;
    pub const S16: f32 = 16.0;
    pub const S24: f32 = 24.0;
    pub const S32: f32 = 32.0;
}

pub mod stroke {
    pub const THIN: f32 = 1.0;
    pub const BRAND: f32 = 2.0;
}

pub mod text {
    pub const BRAND_LARGE: TypeStyle = new(128.0, 400, 1.0, -10.24);
    pub const BRAND_MEDIUM: TypeStyle = new(48.0, 400, 1.05, -3.84);
    pub const BRAND_SMALL: TypeStyle = new(18.0, 400, 1.1, -1.44);
    pub const TITLE_LARGE: TypeStyle = new(32.0, 400, 1.2, -1.6);
    pub const TITLE_MEDIUM: TypeStyle = new(20.0, 400, 1.3, -0.8);
    pub const TITLE_SMALL: TypeStyle = new(15.0, 600, 1.333, -0.3);
    pub const BODY_LARGE: TypeStyle = new(15.0, 400, 1.6, -0.15);
    pub const BODY_MEDIUM: TypeStyle = new(13.0, 400, 1.385, -0.13);
    pub const LABEL_MEDIUM: TypeStyle = new(13.0, 600, 1.385, -0.13);
    pub const LABEL_SMALL: TypeStyle = new(12.0, 400, 1.333, 0.0);
}
```
