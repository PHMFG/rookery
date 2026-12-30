use std::f32::consts::TAU;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use gpui::{
    AnyView, App, AppContext, Bounds, Context, Corners, IntoElement, Pixels, Render, RenderImage,
    RenderOnce, Styled, Window, canvas, fill, point, px, size,
};
use image::{Frame, ImageFormat, RgbaImage};
use rookery_tokens::{Color, radius};
use rookery_ui::{LiveCard, Tile, TileSource, scaled, to_hsla};

pub(super) const COLORS: [Color; 6] = [
    Color::hex(0x3A5F8A),
    Color::hex(0x8A5A3A),
    Color::hex(0x4F7A4A),
    Color::hex(0xB08A3C),
    Color::hex(0x6A4A7A),
    Color::hex(0x2F6F73),
];

const TOP: f32 = 0.0;
const MIDDLE: f32 = 0.5;
const ZOOM: f32 = 1.3;
const SWAY: Duration = Duration::from_secs(4);

struct Bird {
    name: &'static str,
    color: Color,
    focus: f32,
    jpeg: &'static [u8],
}

macro_rules! bird {
    ($name:literal, $color:literal, $focus:expr) => {
        Bird {
            name: concat!($name, ".jpg"),
            color: Color::hex($color),
            focus: $focus,
            jpeg: include_bytes!(concat!("../../photos/", $name, ".jpg")),
        }
    };
}

const BIRDS: [Bird; 18] = [
    bird!("azure-jay", 0x5C6751, MIDDLE),
    bird!("jabiru", 0x7E6E50, TOP),
    bird!("parana-pine", 0x9C9B9A, MIDDLE),
    bird!("great-kiskadee", 0x918B85, MIDDLE),
    bird!("swallow-tailed-hummingbird", 0x385124, MIDDLE),
    bird!("ringed-kingfisher", 0x828C45, MIDDLE),
    bird!("toco-toucan", 0x393726, MIDDLE),
    bird!("blue-and-yellow-macaw", 0x7A8C8E, MIDDLE),
    bird!("rufous-hornero", 0x5B6D8D, MIDDLE),
    bird!("scarlet-ibis", 0xC2ADAA, MIDDLE),
    bird!("roseate-spoonbill", 0x7292C6, MIDDLE),
    bird!("saffron-finch", 0x5C7EA8, MIDDLE),
    bird!("burrowing-owl", 0x78716E, MIDDLE),
    bird!("great-egret", 0x636158, MIDDLE),
    bird!("southern-lapwing", 0x6B6C58, MIDDLE),
    bird!("rufous-bellied-thrush", 0x5679B8, MIDDLE),
    bird!("red-crested-cardinal", 0xA5C6DD, MIDDLE),
    bird!("green-headed-tanager", 0x807E65, MIDDLE),
];

struct Revealed {
    ratio: f32,
    image: Arc<RenderImage>,
}

static REVEALED: LazyLock<Vec<Revealed>> = LazyLock::new(|| BIRDS.iter().map(reveal).collect());

fn reveal(bird: &Bird) -> Revealed {
    let mut pixels = image::load_from_memory_with_format(bird.jpeg, ImageFormat::Jpeg)
        .map_or_else(|_| RgbaImage::new(1, 1), |photo| photo.into_rgba8());
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Revealed {
        ratio: pixels.height() as f32 / pixels.width() as f32,
        image: Arc::new(RenderImage::new(vec![Frame::new(pixels)])),
    }
}

fn bird(number: usize) -> &'static Bird {
    &BIRDS[number % BIRDS.len()]
}

fn revealed(number: usize) -> &'static Revealed {
    &REVEALED[number % BIRDS.len()]
}

pub(crate) struct Birds {
    numbers: Vec<usize>,
}

impl Birds {
    pub fn new(numbers: impl IntoIterator<Item = usize>) -> Arc<Self> {
        Arc::new(Self {
            numbers: numbers.into_iter().collect(),
        })
    }
}

impl TileSource for Birds {
    fn total(&self) -> usize {
        self.numbers.len()
    }

    fn tile(&self, index: usize) -> Tile {
        let number = self.numbers[index];
        Tile {
            width: 1.0,
            height: revealed(number).ratio,
            color: bird(number).color,
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        Some(bird(self.numbers[index]).jpeg.to_vec())
    }

    fn name(&self, index: usize) -> String {
        bird(self.numbers[index]).name.to_owned()
    }

    fn format(&self, _index: usize) -> String {
        "JPG".to_owned()
    }
}

#[derive(IntoElement)]
pub(crate) struct Photo {
    number: usize,
    height: f32,
    radius: f32,
}

impl Photo {
    pub fn new(number: usize, height: f32) -> Self {
        Self {
            number,
            height,
            radius: radius::CONTROL,
        }
    }

    pub fn without_corners(mut self) -> Self {
        self.radius = 0.0;
        self
    }

    pub fn color(number: usize) -> Color {
        bird(number).color
    }
}

impl RenderOnce for Photo {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let focus = bird(self.number).focus;
        let Revealed { ratio, image } = revealed(self.number);
        canvas(
            |_, _, _| (),
            move |area, (), window, _| {
                let whole = covering(area, *ratio, focus);
                let corners = Corners::all(scaled(self.radius).to_pixels(window.rem_size()));
                let _no_gpu_space =
                    window.paint_image(area, whole, corners, image.clone(), 0, false);
            },
        )
        .w_full()
        .h(scaled(self.height))
    }
}

fn covering(area: Bounds<Pixels>, ratio: f32, focus: f32) -> Bounds<Pixels> {
    let width = area.size.width.max(area.size.height / ratio);
    let whole = size(width, width * ratio);
    let overflow = point(
        (whole.width - area.size.width) / 2.0,
        (whole.height - area.size.height) * focus,
    );
    Bounds::new(area.origin - overflow, whole)
}

pub(crate) struct LivingBird {
    number: usize,
    since: Instant,
}

impl LivingBird {
    pub fn new(number: usize, cx: &mut Context<Self>) -> Self {
        Self {
            number,
            since: cx.background_executor().now(),
        }
    }

    pub fn on_card(number: usize, card: LiveCard, cx: &mut App) -> Option<AnyView> {
        let bird = cx.new(|cx| Self::new(number, cx));
        card.ready(cx);
        Some(bird.into())
    }
}

impl Render for LivingBird {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.request_animation_frame();
        let elapsed = cx.background_executor().now() - self.since;
        let angle = elapsed.as_secs_f32() * TAU / SWAY.as_secs_f32();
        let Revealed { image, .. } = revealed(self.number);
        canvas(
            |_, _, _| (),
            move |area, (), window, _| {
                let whole = area.size.map(|side| side * ZOOM);
                let room = (whole.width - area.size.width) * 0.5;
                let shift = point(room * angle.sin(), px(0.0));
                let whole = Bounds::centered_at(area.center() + shift, whole);
                let _no_gpu_space =
                    window.paint_image(area, whole, Corners::default(), image.clone(), 0, false);
            },
        )
        .size_full()
    }
}

const FLYING_BIRD: [&str; 16] = [
    "......####......",
    ".....######.....",
    "....##o####.....",
    "..#########.....",
    ".....#######....",
    ".....########...",
    "....##########..",
    "....###########.",
    "....############",
    ".....###########",
    ".....#########..",
    "......#######...",
    ".......####.....",
    ".......#..#.....",
    ".......#..#.....",
    "......##.##.....",
];

const BLOCK: f32 = 8.0;

#[derive(IntoElement)]
pub(super) struct FlyingBird {
    pub color: Color,
    pub eye: Color,
}

impl RenderOnce for FlyingBird {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |area, (), window, _| {
                let side = scaled(BLOCK).to_pixels(window.rem_size());
                for (row, drawing) in FLYING_BIRD.iter().enumerate() {
                    for (column, mark) in drawing.chars().enumerate() {
                        let color = match mark {
                            '#' => self.color,
                            'o' => self.eye,
                            _ => continue,
                        };
                        let corner = point(side * column as f32, side * row as f32);
                        let block = gpui::Bounds::new(area.origin + corner, size(side, side));
                        window.paint_quad(fill(block, to_hsla(color)));
                    }
                }
            },
        )
        .size(scaled(BLOCK * FLYING_BIRD.len() as f32))
    }
}
