use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Context, ElementId, Entity, EventEmitter,
    InteractiveElement, IntoElement, ParentElement, Pixels, Render, Role,
    StatefulInteractiveElement, Styled, Task, Window, canvas, div, point, px, size,
};
use rookery_tokens::{curve, duration, radius, space};

use crate::card_frame::paint_ring;
use crate::image;
use crate::mosaic::TileSource;
use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::playback::Slide;
use crate::picture::Picture;
use crate::scale::{UiScale, scaled};
use crate::select::Chosen;
use crate::size::{RING, RING_GAP, THUMBNAIL_HEIGHT, THUMBNAIL_MIN_WIDTH};
use crate::tooltip::Tooltip;

const GAP: f32 = space::S8;
const RING_ROOM: f32 = RING + RING_GAP;
const READS_AT_ONCE: usize = 3;

enum Reading {
    InProgress { _task: Task<()> },
    Done(Picture),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    count: usize,
    photo: f32,
    indent: f32,
}

impl Fit {
    fn new(width: f32, total: usize) -> Self {
        let count = ((width + GAP) / (THUMBNAIL_MIN_WIDTH + GAP))
            .floor()
            .max(1.0);
        let photo = ((width + GAP) / count - GAP).max(1.0);
        let count = count as usize;
        let empty = count.saturating_sub(total) as f32;
        Self {
            count,
            photo,
            indent: empty * (photo + GAP) / 2.0,
        }
    }

    fn first(&self, current: usize, total: usize) -> usize {
        let last = total.saturating_sub(self.count);
        current.saturating_sub(self.count / 2).min(last)
    }

    fn visible(&self, position: f64, total: usize) -> Range<usize> {
        let end = (position + self.count as f64).ceil() as usize;
        position.floor() as usize..end.min(total)
    }

    fn left(&self, index: usize, position: f64) -> f32 {
        self.indent + (index as f64 - position) as f32 * (self.photo + GAP)
    }
}

#[derive(Clone, Copy)]
struct Rest {
    first: usize,
    count: usize,
}

struct Move {
    from: f64,
    slide: Slide,
}

impl Move {
    fn position(&self, to: usize, now: Instant) -> f64 {
        let progress = f64::from(self.slide.progress(curve::EASE_OUT, now));
        self.from + (to as f64 - self.from) * progress
    }
}

pub struct ThumbnailRow {
    source: Arc<dyn TileSource>,
    generation: usize,
    current: usize,
    readings: HashMap<usize, Reading>,
    rest: Option<Rest>,
    moving: Option<Move>,
}

impl EventEmitter<Chosen> for ThumbnailRow {}

impl ThumbnailRow {
    pub fn new(source: Arc<dyn TileSource>, current: usize, cx: &mut Context<Self>) -> Self {
        cx.on_release(|row, cx| {
            for image in row.forget(|_| false) {
                cx.drop_image(image, None);
            }
        })
        .detach();
        Self {
            source,
            generation: 0,
            current,
            readings: HashMap::new(),
            rest: None,
            moving: None,
        }
    }

    pub fn current(&self) -> usize {
        self.current
    }

    pub fn set_current(&mut self, current: usize, cx: &mut Context<Self>) {
        if self.current != current {
            self.current = current;
            cx.notify();
        }
    }

    pub fn set_source(
        &mut self,
        source: Arc<dyn TileSource>,
        current: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.release(|_| false, window);
        self.source = source;
        self.generation += 1;
        self.current = current;
        self.rest = None;
        self.moving = None;
        cx.notify();
    }

    pub fn rearrange(
        &mut self,
        source: Arc<dyn TileSource>,
        current: usize,
        where_it_was: impl Fn(usize) -> Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reach = self.rest.map_or(0, |rest| 2 * rest.count);
        let end = current.saturating_add(reach + 1).min(source.total());
        let images = (current.saturating_sub(reach)..end)
            .filter_map(|index| {
                let reading = self.readings.remove(&where_it_was(index)?)?;
                matches!(reading, Reading::Done(Picture::Image(_))).then_some((index, reading))
            })
            .collect();
        self.set_source(source, current, window, cx);
        self.readings = images;
    }

    fn forget(&mut self, stays: impl Fn(usize) -> bool) -> Vec<Arc<gpui::RenderImage>> {
        self.readings
            .extract_if(|index, _| !stays(*index))
            .filter_map(|(_, reading)| match reading {
                Reading::Done(picture) => Some(picture.into_image()?.plate),
                Reading::InProgress { .. } => None,
            })
            .collect()
    }

    fn release(&mut self, stays: impl Fn(usize) -> bool, window: &mut Window) {
        for image in self.forget(stays) {
            let _already_gone = window.drop_image(image);
        }
    }

    fn position(&mut self, fit: &Fit, cx: &mut App) -> f64 {
        let (now, still) = (now(cx), still(cx));
        let first = fit.first(self.current, self.source.total());
        let before = self.rest.replace(Rest {
            first,
            count: fit.count,
        });
        if let Some(before) = before
            && before.first != first
        {
            let from = match &self.moving {
                Some(moving) => moving.position(before.first, now),
                None => before.first as f64,
            };
            let is_near = (first as f64 - from).abs() <= fit.count as f64;
            let slides = is_near && before.count == fit.count && !still;
            self.moving = slides.then(|| Move {
                from,
                slide: Slide::new(duration::SLIDE, now),
            });
        }
        self.moving.take_if(|moving| moving.slide.finished(now));
        match &self.moving {
            Some(moving) => moving.position(first, now),
            None => first as f64,
        }
    }

    fn read_nearby(
        &mut self,
        visible: &Range<usize>,
        margin: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let end = (visible.end + margin).min(self.source.total());
        let nearby = visible.start.saturating_sub(margin)..end;
        self.release(|index| nearby.contains(&index), window);
        let in_progress = self
            .readings
            .values()
            .filter(|reading| matches!(reading, Reading::InProgress { .. }))
            .count();
        let mut missing: Vec<usize> = nearby
            .filter(|index| !self.readings.contains_key(index))
            .collect();
        missing
            .sort_unstable_by_key(|index| (!visible.contains(index), index.abs_diff(self.current)));
        for index in missing
            .into_iter()
            .take(READS_AT_ONCE.saturating_sub(in_progress))
        {
            let _task = self.read(index, cx);
            self.readings.insert(index, Reading::InProgress { _task });
        }
    }

    fn read(&self, index: usize, cx: &mut Context<Self>) -> Task<()> {
        let source = Arc::clone(&self.source);
        let read = cx
            .background_executor()
            .spawn(async move { image::open(&source.thumbnail(index)?) });
        cx.spawn(async move |row, cx| {
            let image = read.await;
            let _row_closed = row.update(cx, |row, cx| {
                let picture = match image {
                    Some(image) => Picture::Image(image),
                    None => row.source.icon(index).map_or(Picture::Color, Picture::Icon),
                };
                row.readings.insert(index, Reading::Done(picture));
                cx.notify();
            });
        })
    }

    fn picture(&self, index: usize) -> Picture {
        match self.readings.get(&index) {
            Some(Reading::Done(picture)) => picture.clone(),
            Some(Reading::InProgress { .. }) | None => Picture::Color,
        }
    }

    fn photo(&self, index: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (picture, color) = (self.picture(index), self.source.tile(index).color);
        let is_current = index == self.current;
        let generation = self.generation;
        let name = self.source.name(index);
        let drawing = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                picture.paint(area, radius::CONTROL, color, window, cx);
                if is_current {
                    paint_ring(area, radius::CONTROL, 1.0, window, cx);
                }
            },
        );
        div()
            .id(ElementId::NamedInteger(
                format!("photo-{generation}").into(),
                index as u64,
            ))
            .role(Role::ListBoxOption)
            .aria_label(name.clone())
            .aria_selected(is_current)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(self.source.total())
            .tooltip_show_delay(Tooltip::delay(cx))
            .tooltip(Tooltip::new(name).on_hover())
            .size_full()
            .child(drawing.size_full())
            .on_click(cx.listener(move |row, _, _, cx| {
                if row.generation == generation {
                    cx.emit(Chosen(index));
                }
            }))
    }

    fn lay_out(
        &mut self,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(Bounds<Pixels>, AnyElement)> {
        let total = self.source.total();
        let scale = UiScale::of(window);
        let fit = Fit::new(scale.points(area.size.width), total);
        let position = self.position(&fit, cx);
        if self.moving.is_some() {
            on_next_frame(window);
        }
        let visible = fit.visible(position, total);
        self.read_nearby(&visible, fit.count / 2, window, cx);
        visible
            .map(|index| {
                let corner = point(scale.draw(fit.left(index, position)), scale.draw(RING_ROOM));
                let place = Bounds::new(
                    area.origin + corner,
                    size(scale.draw(fit.photo), scale.draw(THUMBNAIL_HEIGHT)),
                );
                (place, self.photo(index, cx).into_any_element())
            })
            .collect()
    }
}

fn mask(area: Bounds<Pixels>, scale: UiScale) -> ContentMask<Pixels> {
    let room = point(scale.draw(RING_ROOM), px(0.0));
    ContentMask {
        bounds: Bounds::from_corners(area.origin - room, area.bottom_right() + room),
    }
}

fn photos(row: Entity<ThumbnailRow>) -> impl IntoElement {
    canvas(
        move |area, window, cx| {
            let laid_out = row.update(cx, |row, cx| row.lay_out(area, window, cx));
            window.with_content_mask(Some(mask(area, UiScale::of(window))), |window| {
                laid_out
                    .into_iter()
                    .map(|(place, mut photo)| {
                        let space = place.size.map(AvailableSpace::Definite);
                        photo.layout_as_root(space, window, cx);
                        photo.prepaint_at(place.origin, window, cx);
                        photo
                    })
                    .collect::<Vec<_>>()
            })
        },
        |area, photos, window, cx| {
            window.with_content_mask(Some(mask(area, UiScale::of(window))), |window| {
                for mut photo in photos {
                    photo.paint(window, cx);
                }
            });
        },
    )
    .size_full()
}

impl Render for ThumbnailRow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("thumbnails")
            .role(Role::ListBox)
            .aria_label("Thumbnails")
            .flex_none()
            .w_full()
            .h(scaled(THUMBNAIL_HEIGHT + 2.0 * RING_ROOM))
            .child(photos(cx.entity()))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Weak;
    use std::time::Duration;

    use ::image::{ImageFormat, Rgb, RgbImage};
    use gpui::{RenderImage, TestAppContext, VisualTestContext};
    use rookery_tokens::{Brand, ColorMode, neutral};

    use super::*;
    use crate::mosaic::Tile;
    use crate::{Motion, set_motion};

    struct Squares(usize);

    impl TileSource for Squares {
        fn total(&self) -> usize {
            self.0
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
    }

    struct Pictures(usize);

    impl TileSource for Pictures {
        fn total(&self) -> usize {
            self.0
        }

        fn tile(&self, _index: usize) -> Tile {
            Squares(self.0).tile(0)
        }

        fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
            match index % 7 {
                3 => None,
                5 => Some(b"not an image".to_vec()),
                _ => {
                    let mut data = Cursor::new(Vec::new());
                    RgbImage::from_pixel(40, 30, Rgb([9, 9, 9]))
                        .write_to(&mut data, ImageFormat::Png)
                        .ok()?;
                    Some(data.into_inner())
                }
            }
        }
    }

    fn images(row: &ThumbnailRow) -> HashMap<usize, Arc<RenderImage>> {
        let done = |(index, reading): (&usize, &Reading)| match reading {
            Reading::Done(Picture::Image(image)) => Some((*index, Arc::clone(&image.plate))),
            Reading::Done(_) | Reading::InProgress { .. } => None,
        };
        row.readings.iter().filter_map(done).collect()
    }

    #[test]
    fn as_many_as_fit_fill_the_width_and_none_is_cut() {
        for (width, count) in [(968.0, 11), (600.0, 6), (168.0, 2), (167.0, 1), (40.0, 1)] {
            let fit = Fit::new(width, 1000);
            assert_eq!(fit.count, count, "in {width}");
            let end = fit.left(count - 1, 0.0) + fit.photo;
            assert!((end - width).abs() < 0.01, "in {width} it ends at {end}");
            assert_eq!(fit.visible(20.0, 1000), 20..20 + count);
        }
    }

    #[test]
    fn the_current_one_is_in_the_middle_except_at_the_ends() {
        let fit = Fit::new(968.0, 43);
        let slot = |current| current - fit.first(current, 43);
        assert_eq!([0, 4, 5, 20, 37, 42].map(slot), [0, 4, 5, 5, 5, 10]);
    }

    #[test]
    fn a_few_photos_stay_together_in_the_middle() {
        let fit = Fit::new(968.0, 3);
        let (start, end) = (fit.left(0, 0.0), fit.left(2, 0.0) + fit.photo);
        assert!((start - (968.0 - end)).abs() < 0.01);
        assert_eq!(fit.visible(0.0, 3), 0..3);
    }

    fn with_row(
        motion: Motion,
        cx: &mut TestAppContext,
    ) -> (Entity<ThumbnailRow>, &mut VisualTestContext) {
        cx.update(|cx| {
            crate::init(cx, Brand::NEUTRAL, ColorMode::Light)
                .expect("the fonts come with the package");
            set_motion(cx, motion);
        });
        let (row, cx) =
            cx.add_window_view(|_, cx| ThumbnailRow::new(Arc::new(Squares(100_000)), 50_000, cx));
        cx.simulate_resize(size(px(968.0), px(64.0)));
        cx.run_until_parked();
        (row, cx)
    }

    #[gpui::test]
    fn only_those_on_screen_and_a_few_nearby_stay_in_memory(cx: &mut TestAppContext) {
        let (row, cx) = with_row(Motion::Reduced, cx);
        for current in [50_000, 50_001, 0, 99_999, 70_000] {
            cx.update(|_, cx| row.update(cx, |row, cx| row.set_current(current, cx)));
            cx.run_until_parked();
            row.read_with(cx, |row, _| {
                assert!(
                    row.readings.len() <= 21,
                    "{current}: {}",
                    row.readings.len()
                );
                let done = |index| matches!(row.readings.get(&index), Some(Reading::Done(_)));
                assert!(done(current), "{current}");
                assert!(
                    row.readings
                        .keys()
                        .all(|index| index.abs_diff(current) <= 15)
                );
            });
        }
    }

    #[gpui::test]
    fn every_image_is_let_go(cx: &mut TestAppContext) {
        for motion in [Motion::Reduced, Motion::Full] {
            let (row, cx) = with_row(motion, cx);
            row.update_in(cx, |row, window, cx| {
                row.set_source(Arc::new(Pictures(400)), 0, window, cx);
            });
            let mut opened: Vec<Weak<RenderImage>> = Vec::new();
            let alive = |opened: &[Weak<RenderImage>]| {
                let mut alive: Vec<_> = opened.iter().filter_map(Weak::upgrade).collect();
                alive.sort_unstable_by_key(Arc::as_ptr);
                alive.dedup_by_key(|image| Arc::as_ptr(image));
                alive.len()
            };
            for current in (0..60).chain([399, 120, 121]) {
                row.update(cx, |row, cx| row.set_current(current, cx));
                cx.run_until_parked();
                cx.executor().advance_clock(Duration::from_millis(30));
                opened.extend(
                    row.read_with(cx, |row, _| images(row))
                        .values()
                        .map(Arc::downgrade),
                );
                assert!(alive(&opened) <= 30, "{motion:?}: {}", alive(&opened));
            }
            assert!(alive(&opened) > 0);
            row.update_in(cx, |row, window, cx| {
                row.set_source(Arc::new(Squares(9)), 0, window, cx);
            });
            cx.run_until_parked();
            assert_eq!(alive(&opened), 0, "{motion:?}");
        }
    }

    #[gpui::test]
    fn the_images_stay_when_the_list_is_rearranged(cx: &mut TestAppContext) {
        let (row, cx) = with_row(Motion::Reduced, cx);
        row.update_in(cx, |row, window, cx| {
            row.set_source(Arc::new(Pictures(400)), 200, window, cx);
        });
        cx.run_until_parked();
        let before = row.read_with(cx, |row, _| images(row));
        let removed = *before.keys().min().expect("some have an image");
        let where_it_was = move |new: usize| Some(new + usize::from(new >= removed));
        let after = row.update_in(cx, |row, window, cx| {
            row.rearrange(Arc::new(Pictures(399)), 199, where_it_was, window, cx);
            assert!(row.moving.is_none());
            images(row)
        });
        assert_eq!(after.len(), before.len() - 1);
        for (new, image) in &after {
            let old = where_it_was(*new).expect("every item was in the list");
            assert!(Arc::ptr_eq(image, &before[&old]), "{new} was {old}");
        }
        let gone = Arc::downgrade(&before[&removed]);
        drop((before, after));
        cx.run_until_parked();
        assert!(gone.upgrade().is_none());
    }

    #[gpui::test]
    fn a_step_slides_and_a_jump_far_away_does_not(cx: &mut TestAppContext) {
        let (row, cx) = with_row(Motion::Full, cx);
        let mut slides = |current| {
            row.update_in(cx, |row, _, cx| {
                row.current = current;
                let fit = Fit::new(968.0, 100_000);
                let position = row.position(&fit, cx);
                (row.moving.is_some(), position)
            })
        };
        assert_eq!(slides(50_001), (true, 49_995.0));
        assert_eq!(slides(90_000), (false, 89_995.0));
    }
}
