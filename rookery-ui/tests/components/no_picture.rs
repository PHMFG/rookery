use std::io::Cursor;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui::{
    AnyWindowHandle, AppContext, Bounds, DevicePixels, Entity, HeadlessAppContext, HeadlessAtlas,
    Hsla, Pixels, PlatformAtlas, PlatformHeadlessRenderer, Result, Scene, Size, point, px, size,
};
use image::{ImageFormat, RgbImage};
use rookery_tokens::{Brand, ColorMode, neutral};
use rookery_ui::{
    Icon, Mosaic, Motion, Selection, ThemeExt, Tile, TileSource, ViewMode, init, set_motion,
    to_hsla,
};

const LONG_ENOUGH: Duration = Duration::from_secs(3);
const VIEWS: [(ViewMode, f32); 3] = [
    (ViewMode::Mosaic, 40.0),
    (ViewMode::Grid, 40.0),
    (ViewMode::List, 20.0),
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct DrawnIcon {
    place: Bounds<Pixels>,
    color: Hsla,
}

type Drawn = Arc<Mutex<Vec<DrawnIcon>>>;

struct IconPainter {
    atlas: Arc<HeadlessAtlas>,
    drawn: Drawn,
}

impl PlatformHeadlessRenderer for IconPainter {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> Result<image::RgbaImage> {
        let scale = size.width.0 as f32 / 600.0;
        let icons = scene.monochrome_sprites.iter().map(|icon| DrawnIcon {
            place: icon
                .bounds
                .map(|place| px((u32::from(place) as f32 / scale).round())),
            color: icon.color,
        });
        *self.drawn.lock().unwrap_or_else(PoisonError::into_inner) = icons.collect();
        Ok(image::RgbaImage::new(
            size.width.0 as u32,
            size.height.0 as u32,
        ))
    }

    fn render_scene(&mut self, _scene: &Scene, _size: Size<DevicePixels>) -> Result<()> {
        Ok(())
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        Arc::clone(&self.atlas) as Arc<dyn PlatformAtlas>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Photo,
    Sound,
    Unknown,
}

struct Files(Vec<Kind>);

impl TileSource for Files {
    fn total(&self) -> usize {
        self.0.len()
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        if self.0[index] != Kind::Photo {
            return None;
        }
        let mut data = Cursor::new(Vec::new());
        RgbImage::new(8, 8)
            .write_to(&mut data, ImageFormat::Png)
            .ok()?;
        Some(data.into_inner())
    }

    fn icon(&self, index: usize) -> Option<Icon> {
        match self.0[index] {
            Kind::Photo => Some(Icon::Image),
            Kind::Sound => Some(Icon::Audio),
            Kind::Unknown => None,
        }
    }
}

fn files(kinds: impl IntoIterator<Item = Kind>) -> Arc<Files> {
    Arc::new(Files(kinds.into_iter().collect()))
}

struct Probe {
    cx: HeadlessAppContext,
    mosaic: Entity<Mosaic>,
    window: AnyWindowHandle,
    drawn: Drawn,
}

impl Probe {
    fn new(kinds: impl IntoIterator<Item = Kind>, view: ViewMode, mode: ColorMode) -> Self {
        let drawn = Drawn::default();
        let seen = Arc::clone(&drawn);
        let mut cx = HeadlessAppContext::with_platform(
            Arc::new(gpui::NoopTextSystem),
            Arc::new(()),
            move || {
                Ok(Some(Box::new(IconPainter {
                    atlas: Arc::new(HeadlessAtlas::default()),
                    drawn: Arc::clone(&seen),
                })))
            },
        );
        cx.update(|cx| {
            init(cx, Brand::NEUTRAL, mode).expect("the fonts come with the package");
            set_motion(cx, Motion::Reduced);
        });
        let source = files(kinds);
        let window = cx
            .open_window(size(px(600.0), px(400.0)), |_, cx| {
                cx.new(|cx| {
                    let mut mosaic = Mosaic::new(source, cx);
                    mosaic.set_view(view, cx);
                    mosaic
                })
            })
            .expect("the window with no screen opens");
        let mosaic = cx
            .update_window(window.into(), |root, _, _| root.downcast::<Mosaic>())
            .expect("the window is open")
            .expect("the root of the window is the mosaic");
        Self {
            cx,
            mosaic,
            window: window.into(),
            drawn,
        }
    }

    fn read_everything(&mut self) {
        for _ in 0..3 {
            self.cx.run_until_parked();
            self.cx.advance_clock(LONG_ENOUGH);
            self.cx
                .update_window(self.window, |_, window, _| window.refresh())
                .expect("the window is open");
        }
        self.cx.run_until_parked();
    }

    fn icons(&mut self) -> Vec<DrawnIcon> {
        self.cx
            .capture_screenshot(self.window)
            .expect("the painter draws the scene");
        self.drawn
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn photo(&mut self, index: usize) -> Bounds<Pixels> {
        let mosaic = &self.mosaic;
        self.cx
            .update(|cx| mosaic.read(cx).photo(index))
            .expect("the item is on screen")
            .origin()
    }
}

#[test]
fn an_item_without_an_image_shows_its_icon_in_the_middle_in_every_view() {
    for (view, side) in VIEWS {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            let mut probe = Probe::new([Kind::Photo, Kind::Sound, Kind::Unknown], view, mode);
            probe.read_everything();
            let photo = probe.photo(1);
            let half = px(side / 2.0);
            let corner = photo.center() - point(half, half);
            let expected = DrawnIcon {
                place: Bounds::new(corner, size(px(side), px(side)))
                    .map(|place| px(f32::from(place).round())),
                color: probe.cx.update(|cx| to_hsla(cx.theme().text.weak)),
            };
            assert_eq!(probe.icons(), [expected], "{view:?} {mode:?}");
        }
    }
}

#[test]
fn the_icon_waits_for_the_answer_that_there_is_no_image() {
    for (view, _) in VIEWS {
        let mut probe = Probe::new([Kind::Sound], view, ColorMode::Light);
        assert_eq!(probe.icons(), [], "{view:?} before the answer");
        probe.read_everything();
        assert_eq!(probe.icons().len(), 1, "{view:?} after the answer");
    }
}

#[test]
fn the_icon_does_not_blink_when_the_list_changes() {
    for (view, _) in VIEWS {
        let mut probe = Probe::new([Kind::Photo, Kind::Sound], view, ColorMode::Light);
        probe.read_everything();
        let mosaic = probe.mosaic.clone();
        probe.cx.update(|cx| {
            mosaic.update(cx, |mosaic, cx| {
                mosaic.remove(&Selection::only(0), files([Kind::Sound]), cx);
            });
        });
        assert_eq!(probe.icons().len(), 1, "{view:?}");
    }
}

#[test]
fn an_image_that_arrives_later_takes_the_place_of_the_icon() {
    for (view, _) in VIEWS {
        let mut probe = Probe::new([Kind::Sound], view, ColorMode::Light);
        probe.read_everything();
        let mosaic = probe.mosaic.clone();
        probe.cx.update(|cx| {
            mosaic.update(cx, |mosaic, cx| {
                mosaic.rearrange(files([Kind::Photo]), Some, cx);
            });
        });
        probe.read_everything();
        assert_eq!(probe.icons(), [], "{view:?}");
    }
}
