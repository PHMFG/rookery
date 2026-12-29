use gpui::px;

use super::Mosaic;
use super::arrangement::{Arrangement, MARGIN, ViewMode};
use crate::tile_layout::{TileLayout, TileRect};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Top {
    Start,
    Item { index: usize, progress: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Anchor {
    top: Top,
    view: ViewMode,
    selected: Option<usize>,
}

impl Anchor {
    fn position(&self, layout: &TileLayout) -> Option<f64> {
        match self.top {
            Top::Start => Some(0.0),
            Top::Item { index, progress } => {
                let place = layout.rect_of(index)?;
                Some(place.top + progress * f64::from(place.height))
            }
        }
    }

    fn in_new_order(
        self,
        total: usize,
        where_it_was: impl Fn(usize) -> Option<usize>,
    ) -> Option<Self> {
        let top = match self.top {
            Top::Start => Top::Start,
            Top::Item { index, progress } => {
                let (distance, nearest) = (0..total)
                    .filter_map(|new| Some((where_it_was(new)?.abs_diff(index), new)))
                    .min()?;
                Top::Item {
                    index: nearest,
                    progress: if distance == 0 { progress } else { 0.0 },
                }
            }
        };
        Some(Self {
            top,
            selected: None,
            ..self
        })
    }
}

impl Mosaic {
    pub fn scroll_offset(&self) -> f64 {
        self.upcoming()
            .map_or(self.scroll_offset, |next| self.resting_place(&next))
    }

    pub fn max_scroll(&self) -> f64 {
        self.upcoming()
            .map_or_else(|| self.drawn_end(), |next| self.end_of(&next))
    }

    pub(super) fn drawn_end(&self) -> f64 {
        self.arrangement
            .as_ref()
            .map_or(0.0, |arrangement| self.end_of(arrangement))
    }

    fn end_of(&self, arrangement: &Arrangement) -> f64 {
        (arrangement.layout.height() + 2.0 * MARGIN - self.window_height).max(0.0)
    }

    fn upcoming(&self) -> Option<Arrangement> {
        let width = self.area.size.width;
        (self.arrangement.is_none() && width > px(0.0)).then(|| self.arrangement_in(width))
    }

    pub(super) fn set_anchor(&mut self) {
        if self.anchor.is_some() {
            return;
        }
        let top = if self.scroll_offset <= 0.0 {
            Some(Top::Start)
        } else {
            self.top_item()
        };
        self.anchor = top.map(|top| Anchor {
            top,
            view: self.view,
            selected: None,
        });
    }

    fn top_item(&self) -> Option<Top> {
        let upcoming = self.upcoming();
        let arrangement = self.arrangement.as_ref().or(upcoming.as_ref())?;
        let scroll = self.scroll_offset.min(self.end_of(arrangement));
        let place = self
            .on_screen(arrangement, scroll)
            .min_by_key(|place| place.index)?;
        Some(Top::Item {
            index: place.index,
            progress: (scroll - place.top) / f64::from(place.height),
        })
    }

    pub(super) fn keep_selected_in_sight(&mut self) {
        let Some(arrangement) = &self.arrangement else {
            return;
        };
        let last_chosen = self.choice.focused();
        let selected = self
            .on_screen(arrangement, self.scroll_offset)
            .map(|place| place.index)
            .filter(|index| self.selection().contains(*index))
            .min_by_key(|index| (last_chosen != Some(*index), *index));
        if let Some(anchor) = &mut self.anchor {
            anchor.selected = selected;
        }
    }

    pub(super) fn anchor_in_new_order(
        &self,
        total: usize,
        where_it_was: impl Fn(usize) -> Option<usize>,
    ) -> Option<Anchor> {
        self.anchor
            .filter(|_| self.arrangement.is_none())?
            .in_new_order(total, where_it_was)
    }

    pub(super) fn resting_place(&self, arrangement: &Arrangement) -> f64 {
        let top = self
            .anchor
            .and_then(|anchor| anchor.position(&arrangement.layout))
            .unwrap_or(self.scroll_offset)
            .min(self.end_of(arrangement));
        self.anchor
            .and_then(|anchor| {
                let index = anchor
                    .selected
                    .filter(|index| self.selection().contains(*index))?;
                let is_back = anchor.view == arrangement.view
                    && self
                        .on_screen(arrangement, top)
                        .any(|place| place.index == index);
                (!is_back).then(|| self.position_showing(index, arrangement, top))?
            })
            .unwrap_or(top)
    }

    fn on_screen(&self, arrangement: &Arrangement, scroll: f64) -> impl Iterator<Item = TileRect> {
        let start = scroll - MARGIN;
        arrangement
            .layout
            .in_range(start..start + self.window_height)
    }

    pub(super) fn position_showing(
        &self,
        index: usize,
        arrangement: &Arrangement,
        scroll: f64,
    ) -> Option<f64> {
        let place = arrangement.layout.rect_of(index)?;
        let end = place.top + f64::from(place.height) + 2.0 * MARGIN;
        let nearest = scroll.max(end - self.window_height).min(place.top);
        Some(nearest.clamp(0.0, self.end_of(arrangement)))
    }
}
