use std::borrow::Cow;
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{
    AppContext, Bounds, Context, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId,
    HeadlessAppContext, HeadlessAtlas, IntoElement, LineLayout, NoopTextSystem, ParentElement,
    Pixels, PlatformAtlas, PlatformHeadlessRenderer, PlatformTextSystem, Render, RenderGlyphParams,
    Result, Scene, Size, Styled, TextRenderingMode, Window, div, px, size,
};
use image::RgbaImage;
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{EmptyState, Icon, init};

const WIDTH: f32 = 260.0;
const HALF_A_SPACE: f32 = 4.2;
const LETTER: Size<DevicePixels> = Size {
    width: DevicePixels(8),
    height: DevicePixels(12),
};

struct BlockLetters(NoopTextSystem);

impl PlatformTextSystem for BlockLetters {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.0.add_fonts(fonts)
    }

    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }

    fn font_id(&self, font: &Font) -> Result<FontId> {
        self.0.font_id(font)
    }

    fn font_metrics(&self, font: FontId) -> FontMetrics {
        self.0.font_metrics(font)
    }

    fn typographic_bounds(&self, font: FontId, glyph: GlyphId) -> Result<Bounds<f32>> {
        self.0.typographic_bounds(font, glyph)
    }

    fn advance(&self, font: FontId, glyph: GlyphId) -> Result<Size<f32>> {
        self.0.advance(font, glyph)
    }

    fn glyph_for_char(&self, font: FontId, letter: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font, letter)
    }

    fn glyph_raster_bounds(&self, _: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        Ok(Bounds {
            size: LETTER,
            ..Bounds::default()
        })
    }

    fn rasterize_glyph(
        &self,
        _: &RenderGlyphParams,
        area: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        let points = area.size.width.0 * area.size.height.0;
        Ok((area.size, vec![255; points as usize]))
    }

    fn layout_line(&self, text: &str, size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.0.layout_line(text, size, runs)
    }

    fn recommended_rendering_mode(&self, font: FontId, size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font, size)
    }
}

struct Letter {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

type Letters = Arc<Mutex<Vec<Letter>>>;

#[derive(Default)]
struct LetterRecorder {
    atlas: Arc<HeadlessAtlas>,
    letters: Letters,
}

impl PlatformHeadlessRenderer for LetterRecorder {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        _size: Size<DevicePixels>,
    ) -> Result<RgbaImage> {
        let monochrome = scene.monochrome_sprites.iter().map(|letter| letter.bounds);
        let subpixel = scene.subpixel_sprites.iter().map(|letter| letter.bounds);
        let mut letters = self.letters.lock().unwrap_or_else(PoisonError::into_inner);
        letters.extend(monochrome.chain(subpixel).map(|bounds| Letter {
            left: f64::from(bounds.origin.x) as f32,
            right: f64::from(bounds.right()) as f32,
            top: f64::from(bounds.origin.y) as f32,
            bottom: f64::from(bounds.bottom()) as f32,
        }));
        Ok(RgbaImage::new(1, 1))
    }

    fn render_scene(&mut self, _scene: &Scene, _size: Size<DevicePixels>) -> Result<()> {
        Ok(())
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        Arc::clone(&self.atlas) as Arc<dyn PlatformAtlas>
    }
}

struct Narrow;

impl Render for Narrow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(EmptyState::new(
            Icon::Import,
            "Nothing here yet",
            "Drop files or folders anywhere in the window.",
        ))
    }
}

fn lines(mut letters: Vec<Letter>) -> Vec<Letter> {
    letters.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut lines: Vec<Letter> = Vec::new();
    for letter in letters {
        match lines.last_mut() {
            Some(line) if letter.top < line.bottom => {
                line.left = line.left.min(letter.left);
                line.right = line.right.max(letter.right);
                line.bottom = line.bottom.max(letter.bottom);
            }
            _ => lines.push(letter),
        }
    }
    lines
}

#[test]
fn every_line_of_a_long_sentence_is_centered() {
    let letters = Letters::default();
    let recorded = Arc::clone(&letters);
    let text_system = Arc::new(BlockLetters(NoopTextSystem));
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), move || {
        Ok(Some(Box::new(LetterRecorder {
            letters: Arc::clone(&recorded),
            ..LetterRecorder::default()
        })))
    });
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))
        .expect("the fonts come with the package");
    let window = cx
        .open_window(size(px(WIDTH), px(200.0)), |_, cx| cx.new(|_| Narrow))
        .expect("the window without a screen opens");
    cx.run_until_parked();
    cx.capture_screenshot(window.into())
        .expect("the recorder never fails");
    let scale = cx
        .update_window(window.into(), |_, window, _| window.scale_factor())
        .expect("the window is open");
    let letters = std::mem::take(&mut *letters.lock().unwrap_or_else(PoisonError::into_inner));
    let centers: Vec<f32> = lines(letters)
        .iter()
        .map(|line| (line.left + line.right) / (2.0 * scale))
        .collect();
    assert!(centers.len() > 2, "the sentence did not wrap: {centers:?}");
    for center in &centers {
        assert!((center - WIDTH / 2.0).abs() < HALF_A_SPACE, "{centers:?}");
    }
}
