use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, HeadlessAppContext, InputEvent, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, NoopTextSystem, px, size,
};
use image::{ImageFormat, Rgb, RgbImage};
use rookery_tokens::{Brand, Color, ColorMode};
use rookery_ui::{Mosaic, Motion, Selection, Tile, TileSource, ViewMode, init, set_motion};

use crate::painter::PhotoPainter;

const LONG_ENOUGH: Duration = Duration::from_secs(3);
const VIEWS: [ViewMode; 3] = [ViewMode::Mosaic, ViewMode::Grid, ViewMode::List];
const MOTIONS: [Motion; 2] = [Motion::Reduced, Motion::Full];

struct ColoredTiles {
    photos: Vec<u8>,
}

impl ColoredTiles {
    fn new(photos: impl IntoIterator<Item = u8>) -> Arc<Self> {
        Arc::new(Self {
            photos: photos.into_iter().collect(),
        })
    }
}

impl TileSource for ColoredTiles {
    fn total(&self) -> usize {
        self.photos.len()
    }

    fn tile(&self, index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: Color::hex(u32::from(self.photos[index]) << 16),
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        let mut data = Cursor::new(Vec::new());
        RgbImage::from_pixel(8, 8, Rgb([self.photos[index], 0, 0]))
            .write_to(&mut data, ImageFormat::Png)
            .ok()?;
        Some(data.into_inner())
    }
}

struct Probe {
    cx: HeadlessAppContext,
    mosaic: Entity<Mosaic>,
    window: AnyWindowHandle,
}

impl Probe {
    fn new(photos: impl IntoIterator<Item = u8>, view: ViewMode, motion: Motion) -> Self {
        let mut cx =
            HeadlessAppContext::with_platform(Arc::new(NoopTextSystem), Arc::new(()), || {
                Ok(Some(Box::new(PhotoPainter::default())))
            });
        cx.update(|cx| {
            init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
            set_motion(cx, motion);
        });
        let window = cx
            .open_window(size(px(600.0), px(400.0)), |_, cx| {
                cx.new(|cx| {
                    let mut mosaic = Mosaic::new(ColoredTiles::new(photos), cx);
                    mosaic.set_view(view, cx);
                    mosaic
                })
            })
            .expect("the window with no screen opens");
        let mosaic = cx
            .update_window(window.into(), |root, _, _| root.downcast::<Mosaic>())
            .expect("the window is open")
            .expect("the root of the window is the mosaic");
        let mut probe = Self {
            cx,
            mosaic,
            window: window.into(),
        };
        probe.wait();
        probe
    }

    fn wait(&mut self) {
        for _ in 0..3 {
            self.cx.run_until_parked();
            self.cx.advance_clock(LONG_ENOUGH);
            self.cx
                .update_window(self.window, |_, window, _| window.refresh())
                .expect("the window is open");
        }
        self.cx.run_until_parked();
    }

    fn change(&mut self, transition: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>)) {
        self.cx.update(|cx| self.mosaic.update(cx, transition));
        self.wait();
    }

    fn change_and_click_before_drawing(
        &mut self,
        index: usize,
        transition: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>),
    ) -> Vec<usize> {
        let mosaic = &self.mosaic;
        self.cx
            .update_window(self.window, |_, window, cx| {
                let photo = mosaic.read(cx).photo(index);
                let position = photo.expect("the item is on screen").origin().center();
                mosaic.update(cx, transition);
                let press = MouseDownEvent {
                    position,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                    first_mouse: false,
                };
                let detached = MouseUpEvent {
                    position,
                    modifiers: Modifiers::default(),
                    button: MouseButton::Left,
                    click_count: 1,
                };
                window.dispatch_event(press.to_platform_input(), cx);
                window.dispatch_event(detached.to_platform_input(), cx);
                mosaic.read(cx).selection().indices().collect()
            })
            .expect("the window is open")
    }

    fn set_source(&mut self, photos: impl IntoIterator<Item = u8>) {
        let mosaic = self.mosaic.clone();
        self.cx
            .update_window(self.window, |_, window, cx| {
                mosaic.update(cx, |mosaic, cx| {
                    mosaic.set_source(ColoredTiles::new(photos), window, cx);
                });
            })
            .expect("the window is open");
        self.wait();
    }

    fn on_screen(&mut self) -> Vec<u8> {
        let screen = self
            .cx
            .capture_screenshot(self.window)
            .expect("the painter draws the scene");
        let scale = screen.width() as f32 / 600.0;
        let mosaic = &self.mosaic;
        self.cx.update(|cx| {
            (0..)
                .map_while(|index| mosaic.read(cx).photo(index))
                .map(|photo| photo.origin().center())
                .filter(|middle| middle.y < px(400.0))
                .map(|middle| {
                    let point = |place| (f32::from(place) * scale) as u32;
                    screen.get_pixel(point(middle.x), point(middle.y)).0[0]
                })
                .collect()
        })
    }
}

fn check(correct: &[u8], start_probe: impl Fn(ViewMode, Motion) -> Vec<u8>) {
    let combinations = VIEWS
        .into_iter()
        .flat_map(|view| MOTIONS.map(|motion| (view, motion)));
    let wrong: Vec<String> = combinations
        .filter_map(|(view, motion)| {
            let found = start_probe(view, motion);
            (found != correct).then(|| format!("{view:?} {motion:?}: {found:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "expected {correct:?}, and got {wrong:#?}");
}

#[test]
fn removing_one_leaves_each_photo_on_its_own_item() {
    check(&[2, 3, 4], |view, motion| {
        let mut probe = Probe::new(1..=4, view, motion);
        assert_eq!(probe.on_screen(), [1, 2, 3, 4]);
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::only(0), ColoredTiles::new(2..=4), cx);
        });
        probe.on_screen()
    });
}

#[test]
fn removing_more_than_the_animation_shows_leaves_each_photo_on_its_own_item() {
    check(&[1, 15, 16, 17], |view, motion| {
        let mut probe = Probe::new(1..=17, view, motion);
        probe.change(|mosaic, cx| {
            let stay = ColoredTiles::new([1, 15, 16, 17]);
            mosaic.remove(&Selection::from_range(1..14), stay, cx);
        });
        probe.on_screen()
    });
}

#[test]
fn rearranging_leaves_each_photo_on_its_own_item() {
    check(&[4, 9, 1, 2], |view, motion| {
        let mut probe = Probe::new(1..=4, view, motion);
        probe.change(|mosaic, cx| {
            let before = [Some(3), None, Some(0), Some(1)];
            mosaic.rearrange(ColoredTiles::new([4, 9, 1, 2]), move |new| before[new], cx);
        });
        probe.on_screen()
    });
}

#[test]
fn removing_right_after_changing_the_column_leaves_each_photo_on_its_own_item() {
    check(&[2, 3, 4], |view, motion| {
        let mut probe = Probe::new(1..=4, view, motion);
        probe.change(|mosaic, cx| {
            mosaic.set_column_width(150.0, cx);
            mosaic.remove(&Selection::only(0), ColoredTiles::new(2..=4), cx);
        });
        probe.on_screen()
    });
}

#[test]
fn removing_while_the_window_is_not_drawing_leaves_each_photo_on_its_own_item() {
    check(&[2, 3, 4], |view, motion| {
        let mut probe = Probe::new(1..=4, view, motion);
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::only(0), ColoredTiles::new(2..=4), cx);
            cx.background_executor().advance_clock(LONG_ENOUGH);
        });
        probe.on_screen()
    });
}

#[test]
fn removing_before_changing_the_view_leaves_each_photo_on_its_own_item() {
    check(&[2, 3, 4], |view, motion| {
        let mut probe = Probe::new(1..=4, view, motion);
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::only(0), ColoredTiles::new(2..=4), cx);
            let other = match view {
                ViewMode::List => ViewMode::Mosaic,
                ViewMode::Mosaic => ViewMode::Grid,
                ViewMode::Grid => ViewMode::List,
            };
            mosaic.set_view(other, cx);
        });
        probe.on_screen()
    });
}

#[test]
fn highlighting_matches_leaves_each_photo_on_its_own_item() {
    check(&[2, 4, 6], |view, motion| {
        let mut probe = Probe::new(1..=6, view, motion);
        probe.change(|mosaic, cx| {
            let matching = ColoredTiles::new([2, 4, 6]);
            mosaic.highlight_matches(matching, |new| Some(new * 2 + 1), cx);
        });
        probe.on_screen()
    });
}

#[test]
fn replacing_the_source_leaves_each_photo_on_its_own_item() {
    check(&[7, 8, 1], |view, motion| {
        let mut probe = Probe::new(1..=4, view, motion);
        probe.set_source([7, 8, 1]);
        probe.on_screen()
    });
}

#[test]
fn removing_twice_before_the_frame_leaves_each_photo_on_its_own_item() {
    check(&[4, 5], |view, motion| {
        let mut probe = Probe::new(1..=5, view, motion);
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::from_range(0..2), ColoredTiles::new(3..=5), cx);
            mosaic.remove(&Selection::only(0), ColoredTiles::new(4..=5), cx);
        });
        probe.on_screen()
    });
}

#[test]
fn removing_and_sniffing_before_the_frame_leaves_each_photo_on_its_own_item() {
    check(&[3, 5], |view, motion| {
        let mut probe = Probe::new(1..=5, view, motion);
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::from_range(0..2), ColoredTiles::new(3..=5), cx);
            mosaic.highlight_matches(ColoredTiles::new([3, 5]), |new| Some(new * 2), cx);
        });
        probe.on_screen()
    });
}

#[test]
fn a_photo_waits_for_the_frame_after_the_list_changes() {
    for motion in MOTIONS {
        let mut probe = Probe::new(1..=5, ViewMode::Mosaic, motion);
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::from_range(0..2), ColoredTiles::new(3..=5), cx);
            assert!((0..5).all(|index| mosaic.photo(index).is_none()));
        });
        assert_eq!(probe.on_screen(), [3, 4, 5], "{motion:?}");
    }
}

#[test]
fn a_click_before_the_frame_does_not_select_another_item() {
    for (view, motion) in VIEWS
        .into_iter()
        .flat_map(|view| MOTIONS.map(|motion| (view, motion)))
    {
        let mut probe = Probe::new(1..=5, view, motion);
        let selected = probe.change_and_click_before_drawing(1, |mosaic, cx| {
            mosaic.remove(&Selection::only(0), ColoredTiles::new(2..=5), cx);
        });
        assert!(
            selected.is_empty() || selected == [0],
            "{view:?} {motion:?}: the click was on photo 2 and selected {selected:?}"
        );
    }
}
