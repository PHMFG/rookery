use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, ImageId, Window};
use rookery_tokens::{Color, duration};

use super::arrangement::Viewport;
use super::motions::{Farewell, Ghost, Leaving, Transition, WhereItWas};
use super::{ImageState, Mosaic, TileSource};
use crate::image::Thumbnail;
use crate::motion::clock::{now, still};
use crate::motion::playback::Timeline;
use crate::selection::Selection;

const MAX_ANIMATED_REMOVALS: usize = 12;

pub(super) struct Leftovers {
    images: HashMap<usize, Thumbnail>,
    without_image: HashSet<usize>,
    where_it_was: WhereItWas,
}

impl Mosaic {
    pub(super) fn form(
        &mut self,
        where_it_was: WhereItWas,
        after: Duration,
        cx: &mut Context<Self>,
    ) {
        let viewport = Viewport {
            area: self.area,
            scroll: self.scroll_offset,
        };
        self.transition = self
            .arrangement
            .take()
            .filter(|_| !still(cx))
            .map(|before| Transition {
                before,
                viewport,
                where_it_was,
                since: now(cx) + after,
            });
    }

    pub fn set_source(
        &mut self,
        source: Arc<dyn TileSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.release_distant(&[], window);
        self.interrupt();
        self.receive(source, cx);
    }

    fn receive(&mut self, source: Arc<dyn TileSource>, cx: &mut Context<Self>) {
        self.source = source;
        self.generation += 1;
        self.live = None;
        self.arrangement = None;
        self.anchor = None;
        self.to_reveal = None;
        self.wait = None;
        self.marquee = None;
        self.pressed = None;
        self.first_visible = None;
        self.highlighted = None;
        self.seen.clear();
        self.arrivals.forget();
        self.landings.clear();
        self.queue.clear();
        self.set_selection(Selection::none(), cx);
    }

    fn keep_images(&mut self, where_it_was: WhereItWas) {
        let images = self
            .images
            .drain()
            .filter_map(|(index, image)| match image {
                ImageState::Ready(image) => Some((index, image)),
                ImageState::Opening { .. } | ImageState::Missing => None,
            })
            .collect();
        self.leftovers = Some(Leftovers {
            images,
            without_image: std::mem::take(&mut self.without_image),
            where_it_was,
        });
    }

    pub fn rearrange(
        &mut self,
        source: Arc<dyn TileSource>,
        where_it_was: impl Fn(usize) -> Option<usize> + 'static,
        cx: &mut Context<Self>,
    ) {
        let where_it_was: WhereItWas = Rc::new(where_it_was);
        let anchor = self.anchor_in_new_order(source.total(), &*where_it_was);
        self.interrupt();
        self.keep_images(Rc::clone(&where_it_was));
        self.form(where_it_was, Duration::ZERO, cx);
        self.receive(source, cx);
        self.anchor = anchor;
    }

    pub fn remove(
        &mut self,
        removed: &Selection,
        source: Arc<dyn TileSource>,
        cx: &mut Context<Self>,
    ) {
        let animates = removed.len() <= MAX_ANIMATED_REMOVALS && !still(cx);
        let leaving = |mosaic: &Self, index: usize| {
            let new_index = removed.index_without_selected(index);
            let tile = mosaic.source.tile(index);
            new_index
                .is_none()
                .then_some((Farewell::Unravel, None, tile.color))
        };
        let ghosts = if animates {
            self.send_off(leaving)
        } else {
            Vec::new()
        };
        let from_removed = removed.clone();
        let where_it_was: WhereItWas =
            Rc::new(move |new_index| Some(from_removed.where_it_was(new_index)));
        let anchor = self.anchor_in_new_order(source.total(), &*where_it_was);
        self.keep_images(Rc::clone(&where_it_was));
        self.leaving = (!ghosts.is_empty()).then(|| Leaving {
            ghosts,
            timeline: Timeline::new(duration::CONTENT, now(cx)),
            scroll: self.scroll_offset,
            hides_new: false,
        });
        let wait = match self.leaving {
            Some(_) => duration::CONTENT,
            None => Duration::ZERO,
        };
        self.form(where_it_was, wait, cx);
        if !animates {
            self.transition = None;
        }
        self.receive(source, cx);
        self.anchor = anchor;
    }

    pub fn highlight_matches(
        &mut self,
        source: Arc<dyn TileSource>,
        where_it_was: impl Fn(usize) -> Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let in_view: HashSet<usize> = self.seen.iter().map(|seen_item| seen_item.index).collect();
        let stay: HashMap<usize, usize> = (0..source.total())
            .filter_map(|new_index| where_it_was(new_index).map(|old| (old, new_index)))
            .filter(|(old, _)| in_view.contains(old))
            .collect();
        let ghosts = if still(cx) {
            Vec::new()
        } else {
            self.send_off(|mosaic, index| {
                let new_index = stay.get(&index).copied();
                let farewell = if new_index.is_some() {
                    Farewell::Stay
                } else {
                    Farewell::Cover
                };
                Some((farewell, new_index, mosaic.source.tile(index).color))
            })
        };
        self.interrupt();
        let came_from: HashMap<usize, usize> = stay
            .into_iter()
            .map(|(old, new_index)| (new_index, old))
            .collect();
        self.keep_images(Rc::new(move |new_index| came_from.get(&new_index).copied()));
        self.leaving = (!ghosts.is_empty()).then(|| Leaving {
            ghosts,
            timeline: Timeline::new(duration::CONTENT, now(cx)),
            scroll: 0.0,
            hides_new: true,
        });
        self.receive(source, cx);
        self.scroll_offset = 0.0;
    }

    fn send_off(
        &self,
        decide: impl Fn(&Self, usize) -> Option<(Farewell, Option<usize>, Color)>,
    ) -> Vec<Ghost> {
        self.seen
            .iter()
            .filter_map(|seen_item| {
                let (farewell, new_index, color) = decide(self, seen_item.index)?;
                Some(Ghost {
                    photo: seen_item.photo,
                    item: seen_item.item,
                    color,
                    picture: self.picture(seen_item.index),
                    farewell,
                    new_index,
                })
            })
            .collect()
    }

    fn interrupt(&mut self) {
        self.transition = None;
        let ghosts = self
            .leaving
            .take()
            .into_iter()
            .flat_map(|leaving| leaving.ghosts)
            .filter_map(|ghost| ghost.picture.into_image());
        self.to_release.extend(ghosts);
        if let Some(leftovers) = self.leftovers.take() {
            self.to_release.extend(leftovers.images.into_values());
        }
    }

    pub(super) fn finish_motions(&mut self, cx: &Context<Self>) {
        let now = now(cx);
        self.landings.retain(|_, timeline| !timeline.finished(now));
        self.transition
            .take_if(|transition| transition.finished(now));
        let leaving = self
            .leaving
            .take_if(|leaving| leaving.timeline.finished(now));
        let ghosts = leaving
            .into_iter()
            .flat_map(|leaving| leaving.ghosts)
            .filter_map(|ghost| ghost.picture.into_image());
        self.to_release.extend(ghosts);
    }

    fn plates_in_use(&self) -> HashSet<ImageId> {
        let ready = self.images.values().filter_map(|image| match image {
            ImageState::Ready(image) => Some(image),
            ImageState::Opening { .. } | ImageState::Missing => None,
        });
        let departing = self
            .leaving
            .iter()
            .flat_map(|leaving| &leaving.ghosts)
            .filter_map(|ghost| ghost.picture.image());
        ready.chain(departing).map(|image| image.plate.id).collect()
    }

    pub(super) fn reuse_leftovers(&mut self, nearby: &[usize]) {
        let Some(mut leftovers) = self.leftovers.take() else {
            return;
        };
        for new_index in nearby {
            let Some(old) = (leftovers.where_it_was)(*new_index) else {
                continue;
            };
            if let Some(image) = leftovers.images.remove(&old) {
                self.images.insert(*new_index, ImageState::Ready(image));
            }
            if leftovers.without_image.contains(&old) {
                self.without_image.insert(*new_index);
            }
        }
        self.to_release.extend(leftovers.images.into_values());
    }

    pub(super) fn release_leftovers(&mut self, window: &mut Window) {
        if self.to_release.is_empty() {
            return;
        }
        let in_use = self.plates_in_use();
        for image in self.to_release.drain(..) {
            if !in_use.contains(&image.plate.id) {
                let _already_gone = window.drop_image(image.plate);
            }
        }
    }
}
