use std::borrow::Cow;
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext, Bounds, ClickEvent, Context, DevicePixels,
    Entity, Font, FontId, FontMetrics, FontRun, GlyphId, HeadlessAppContext, HeadlessAtlas,
    IntoElement, Keystroke, LineLayout, NoopTextSystem, ParentElement, Pixels, PlatformAtlas,
    PlatformHeadlessRenderer, PlatformTextSystem, Render, RenderGlyphParams, Result, ScaledPixels,
    Scene, Size, Styled, TextRenderingMode, Window, div, point, px, size,
};
use image::RgbaImage;
use rookery_tokens::{Brand, ColorMode, neutral, space};
use rookery_ui::{
    EmptyState, Icon, IconButton, ListColumn, MenuAnchor, MenuCommand, Mosaic, Motion, NavItem,
    Notice, Notices, Overlay, Plate, PopupMenu, ProgressBar, PropertyRow, SearchBox,
    SegmentedControl, Select, Stage, Tabs, TextField, TextSize, Tile, TileSource, Tooltip,
    ViewMode, WindowFrame, init, scaled, set_motion, set_text_size,
};

use crate::accessibility::CHECKS;

const SMALLEST: Size<Pixels> = size(px(344.0), px(900.0));
const LAPTOP: Size<Pixels> = size(px(1440.0), px(900.0));
const ROOM_FOR_THE_FOCUS_RING: f32 = 8.0;
const SCREEN_SCALE: f32 = 2.0;
const GLYPH_WIDTH: f32 = 0.5;
const GLYPH_HEIGHT: f32 = 0.7;

#[derive(Clone, Default)]
struct Seen {
    outside: Vec<String>,
    writing: Vec<String>,
    surfaces: Vec<String>,
}

type LastSeen = Arc<Mutex<Seen>>;

struct BlockText(NoopTextSystem);

impl PlatformTextSystem for BlockText {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.0.add_fonts(fonts)
    }

    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> Result<FontId> {
        self.0.font_id(descriptor)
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

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        let em = f32::from(params.font_size) * params.scale_factor;
        let (width, height) = ((em * GLYPH_WIDTH) as i32, (em * GLYPH_HEIGHT) as i32);
        Ok(Bounds::new(
            point(DevicePixels(0), DevicePixels(-height)),
            size(DevicePixels(width), DevicePixels(height)),
        ))
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        place: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(params, place)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.0.layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font, font_size)
    }
}

struct EdgeInspector {
    atlas: Arc<HeadlessAtlas>,
    seen: LastSeen,
}

fn crosses(place: Bounds<ScaledPixels>, width: f32) -> (bool, bool) {
    let room = ROOM_FOR_THE_FOCUS_RING * SCREEN_SCALE;
    (
        place.left().0 < room - 1.0,
        place.right().0 > width - room + 1.0,
    )
}

impl PlatformHeadlessRenderer for EdgeInspector {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> Result<RgbaImage> {
        let width = size.width.0 as f32;
        let writing = scene.monochrome_sprites.iter().filter_map(|sprite| {
            let place = sprite.bounds.intersect(&sprite.content_mask.bounds);
            let (left, right) = crosses(place, width);
            (left || right).then(|| format!("text or icon at {place:?}"))
        });
        let surfaces = scene.quads.iter().filter_map(|quad| {
            let place = quad.bounds.intersect(&quad.content_mask.bounds);
            let (left, right) = crosses(place, width);
            (left != right).then(|| format!("surface at {place:?}"))
        });
        let outside = writing.chain(surfaces).collect();
        let places = |place: &Bounds<ScaledPixels>| format!("{place:?}");
        let writing = scene.monochrome_sprites.iter();
        let writing = writing.map(|sprite| places(&sprite.bounds)).collect();
        let surfaces = scene.quads.iter();
        let surfaces = surfaces.map(|quad| places(&quad.bounds)).collect();
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Seen {
            outside,
            writing,
            surfaces,
        };
        Ok(RgbaImage::new(1, 1))
    }

    fn render_scene(&mut self, _scene: &Scene, _size: Size<DevicePixels>) -> Result<()> {
        Ok(())
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        Arc::clone(&self.atlas) as Arc<dyn PlatformAtlas>
    }
}

type Drawing = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct Page {
    drawing: Drawing,
    margin: f32,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(scaled(self.margin))
            .child((self.drawing)(window, cx))
    }
}

struct Screen {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    seen: LastSeen,
}

impl Screen {
    fn open(
        area: Size<Pixels>,
        margin: f32,
        setup: impl FnOnce(&mut Window, &mut App) -> Drawing,
    ) -> Self {
        let seen = LastSeen::default();
        let to_note = Arc::clone(&seen);
        let mut cx = HeadlessAppContext::with_platform(
            Arc::new(BlockText(NoopTextSystem)),
            Arc::new(()),
            move || {
                Ok(Some(Box::new(EdgeInspector {
                    atlas: Arc::default(),
                    seen: Arc::clone(&to_note),
                })))
            },
        );
        cx.update(|cx| {
            init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
            set_motion(cx, Motion::Reduced);
            set_text_size(cx, TextSize::from_percent(200));
        });
        let window = cx
            .open_window(area, |window, cx| {
                let drawing = setup(window, cx);
                let page = cx.new(|_| Page { drawing, margin });
                cx.new(|cx| Stage::new(page, window, cx))
            })
            .expect("the window with no screen opens")
            .into();
        Self { cx, window, seen }
    }

    fn press(&mut self, key: &'static str) {
        let key = Keystroke::parse(key).expect("a known key");
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_keystroke(key, cx);
            })
            .expect("the window is open");
    }

    fn see(&mut self) -> Seen {
        self.cx.run_until_parked();
        self.cx
            .capture_screenshot(self.window)
            .expect("the scene is read");
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.clone()
    }

    fn outside(&mut self) -> Vec<String> {
        self.see().outside
    }

    fn change_text_size(&mut self, percent: u16) {
        self.cx
            .update_window(self.window, |_, _, cx| {
                set_text_size(cx, TextSize::from_percent(percent));
            })
            .expect("the window is open");
    }

    fn see_next_frame(&mut self) -> Seen {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.simulate_next_frame(cx);
            })
            .expect("the window is open");
        self.see()
    }

    fn see_again(&mut self) -> Seen {
        self.cx
            .update_window(self.window, |_, window, _| window.refresh())
            .expect("the window is open");
        self.see()
    }
}

#[test]
fn at_two_hundred_percent_every_component_fits_the_smallest_window_and_a_laptop() {
    for area in [SMALLEST, LAPTOP] {
        for check in CHECKS {
            let mut screen = Screen::open(area, space::S8, check.setup);
            for key in [None, Some("tab"), Some("enter")] {
                if let Some(key) = key {
                    screen.press(key);
                }
                assert!(
                    screen.outside().is_empty(),
                    "{} at {area:?} after {key:?}: {:#?}",
                    check.component,
                    screen.outside()
                );
            }
        }
    }
}

type Setup = fn(&mut Window, &mut App) -> Drawing;

const CROWDED: &[(&str, Setup)] = &[
    ("Select", |_, cx| {
        let kinds = ["Name of the file", "Date of the last change"];
        live(cx.new(|cx| Select::new("Sort", kinds, cx)))
    }),
    ("PopupMenu", |window, cx| {
        let entries = [
            MenuCommand::new("Show in the folder").shortcut("⌘R").into(),
            MenuCommand::new("Delete").into(),
        ];
        let menu = cx.new(|cx| PopupMenu::new("Actions", entries, cx));
        PopupMenu::toggler(&menu)(&ClickEvent::default(), window, cx);
        Box::new(move |_, _| {
            let trigger = IconButton::new("m", Icon::Options, "More actions");
            MenuAnchor::new(trigger, &menu).into_any_element()
        })
    }),
    ("Notice", |window, cx| {
        let notices = cx.new(Notices::new);
        notices.update(cx, |notices, cx| {
            let notice = Notice::progress("Importing 120 of 300 photos", 0.4);
            notices.show(notice.offer("Stop", |_, _| {}), window, cx);
        });
        live(notices)
    }),
    ("SegmentedControl", |_, _| {
        Box::new(|_, _| {
            SegmentedControl::new("s", "Period", 0)
                .option("This week")
                .option("This month")
                .option("This year")
                .into_any_element()
        })
    }),
    ("Tabs", |_, _| {
        Box::new(|_, _| {
            Tabs::new("t", "Sections", 0)
                .tab("General")
                .tab("Notes")
                .tab("History")
                .into_any_element()
        })
    }),
    ("Tooltip", |_, cx| {
        live(cx.new(|_| Tooltip::new("Nothing is selected in this list").shortcut("⌘F")))
    }),
    ("EmptyState", |_, _| {
        Box::new(|_, _| {
            let phrase = "Drop files or folders anywhere in the window.";
            let state = EmptyState::new(Icon::Import, "Nothing here yet", phrase);
            div()
                .flex()
                .justify_center()
                .child(state)
                .into_any_element()
        })
    }),
    ("ProgressBar", |_, _| {
        Box::new(|_, _| ProgressBar::new("p", "Importing", 0.4).into_any_element())
    }),
    ("TextField with an error", |_, cx| {
        let field = cx.new(|cx| TextField::new("Folder name", cx));
        let error = "A folder with this name already exists here.";
        field.update(cx, |field, cx| field.show_error(Some(error.into()), cx));
        live(field)
    }),
    ("Plate", |_, _| {
        Box::new(|_, _| {
            Plate::new("a long signature")
                .in_corner(IconButton::new("c", Icon::Sidebar, "Sidebar"))
                .action(IconButton::new("new", Icon::Plus, "New window"))
                .into_any_element()
        })
    }),
];

fn live<V: Render>(element: Entity<V>) -> Drawing {
    Box::new(move |_, _| element.clone().into_any_element())
}

struct Files;

impl TileSource for Files {
    fn total(&self) -> usize {
        40
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }

    fn data(&self, _index: usize, _column: usize) -> String {
        "3.2 MB".to_owned()
    }
}

fn list_in_columns(_: &mut Window, cx: &mut App) -> Drawing {
    let mosaic = cx.new(|cx| {
        let mut mosaic = Mosaic::new(Arc::new(Files), cx);
        let columns = ["Format", "Dimensions", "Size", "Modified"];
        mosaic.show_columns(columns.map(|name| ListColumn::new(name, 100.0)), cx);
        mosaic.set_view(ViewMode::List, cx);
        mosaic
    });
    Box::new(move |_, _| div().size_full().child(mosaic.clone()).into_any_element())
}

#[test]
fn a_new_text_size_is_right_in_the_first_frame_and_the_scroll_bar_in_the_next() {
    let list: (&str, Setup) = ("Mosaic in columns", list_in_columns);
    let audited = CHECKS.iter().map(|check| (check.component, check.setup));
    for (component, setup) in audited.chain([list]) {
        let mut screen = Screen::open(size(px(800.0), px(600.0)), space::S8, setup);
        screen.see_next_frame();
        for percent in [100, 150, 200] {
            screen.change_text_size(percent);
            let (first, next, settled) =
                (screen.see(), screen.see_next_frame(), screen.see_again());
            assert_eq!(first.writing, settled.writing, "{component} at {percent}%");
            assert_eq!(next.surfaces, settled.surfaces, "{component} at {percent}%");
        }
    }
}

#[test]
fn at_two_hundred_percent_long_text_wraps_instead_of_leaving_the_smallest_window() {
    for (component, setup) in CROWDED {
        let mut screen = Screen::open(SMALLEST, space::S8, setup);
        let outside = screen.outside();
        assert!(outside.is_empty(), "{component}: {outside:#?}");
    }
}

#[test]
fn at_two_hundred_percent_both_overlaid_columns_fit_the_smallest_window() {
    for overlay in [Overlay::Nothing, Overlay::Sidebar, Overlay::Inspector] {
        let mut screen = Screen::open(SMALLEST, 0.0, |_, cx| {
            let search_box = cx.new(|cx| SearchBox::new("Search the library", cx));
            Box::new(move |_, _| {
                let plate = Plate::new("gallery")
                    .in_corner(IconButton::new("c", Icon::Sidebar, "Sidebar"))
                    .action(IconButton::new("new", Icon::Plus, "New window"));
                WindowFrame::new(plate, div())
                    .in_sidebar(NavItem::new("n", Icon::Library, "Library").count("12,480"))
                    .tool(search_box.clone())
                    .tool(IconButton::new("d", Icon::Info, "Details"))
                    .inspector(PropertyRow::new("i", "Dimensions", "4032 × 3024"))
                    .overlay(overlay)
                    .into_any_element()
            })
        });
        assert!(
            screen.outside().is_empty(),
            "{overlay:?}: {:#?}",
            screen.outside()
        );
    }
}
