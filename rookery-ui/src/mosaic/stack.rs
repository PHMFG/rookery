use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Point, Render, SharedString, Styled,
    Window, canvas, div, point, px, size,
};
use rookery_tokens::{Color, curve, duration, radius, space};

use super::arrangement::on_the_way;
use super::motions::paint_photo;
use crate::brood::BETWEEN_CARDS;
use crate::image::Thumbnail;
use crate::motion::clock::{now, on_next_frame};
use crate::motion::entrance::fade_in;
use crate::motion::playback::Slide;
use crate::tooltip::bubble;
use crate::unfold::Unfold;

pub(super) const CARDS_IN_STACK: usize = 3;
const SIDE: f32 = 96.0;
const STEP: f32 = space::S8;
const ARRIVAL: Duration = Duration::from_millis(400 + 2 * 33 + 67);

pub(super) struct DraggedCard {
    pub photo: Bounds<Pixels>,
    pub color: Color,
    pub image: Option<Thumbnail>,
}

pub(super) struct Stack {
    pub cards: Vec<DraggedCard>,
    pub total: SharedString,
    pub since: Option<Instant>,
}

fn at_cursor(photo: Bounds<Pixels>, mouse: Point<Pixels>, level: usize) -> Bounds<Pixels> {
    let largest = f32::from(photo.size.width.max(photo.size.height)).max(1.0);
    let scale = (SIDE / largest).min(1.0);
    let offset = px(STEP * (level + 1) as f32);
    Bounds::new(
        mouse + point(offset, offset),
        size(photo.size.width * scale, photo.size.height * scale),
    )
}

impl Stack {
    fn places(&self, mouse: Point<Pixels>, now: Instant) -> Vec<Bounds<Pixels>> {
        self.cards
            .iter()
            .enumerate()
            .map(|(level, card)| {
                let to = at_cursor(card.photo, mouse, level);
                self.since.map_or(to, |since| {
                    let slide = Slide::new(duration::SLIDE, since + BETWEEN_CARDS * level as u32);
                    on_the_way(card.photo, to, slide.progress(curve::SPRING, now))
                })
            })
            .collect()
    }

    fn count_opacity(&self, now: Instant) -> f32 {
        self.since.map_or(1.0, |since| {
            Slide::new(duration::TEXT, since + ARRIVAL).progress(curve::EASE_OUT, now)
        })
    }
}

impl Render for Stack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = now(cx);
        let count_opacity = self.count_opacity(now);
        if count_opacity < 1.0 {
            on_next_frame(window);
        }
        let mouse = window.mouse_position();
        let photos: Vec<_> = self
            .places(mouse, now)
            .into_iter()
            .zip(&self.cards)
            .map(|(place, card)| (place, card.color, card.image.clone()))
            .collect();
        let stack = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                for (place, color, image) in photos.into_iter().rev() {
                    paint_photo(place, radius::CONTROL, color, image.as_ref(), window);
                }
            },
        );
        let tag = bubble(self.total.clone(), None, Unfold::ready(), cx);
        let several = self.cards.len() > 1;
        let gap = px(STEP);
        div()
            .child(stack.absolute().size_full())
            .children((several && count_opacity > 0.0).then(|| {
                let origin = mouse + point(gap * 2.0, gap * 2.0);
                gpui::anchored()
                    .position(origin)
                    .child(fade_in(tag, count_opacity))
            }))
    }
}

#[cfg(test)]
mod tests {
    use rookery_tokens::neutral;

    use super::*;

    fn stack(count: usize, since: Option<Instant>) -> Stack {
        let photo = Bounds::new(point(px(300.0), px(200.0)), size(px(192.0), px(96.0)));
        Stack {
            cards: (0..count)
                .map(|_| DraggedCard {
                    photo,
                    color: neutral::N300,
                    image: None,
                })
                .collect(),
            total: "3 itens".into(),
            since,
        }
    }

    #[test]
    fn cards_run_to_the_cursor_and_stop_eight_apart() {
        let start = Instant::now();
        let stack = stack(3, Some(start));
        let mouse = point(px(50.0), px(60.0));
        assert_eq!(stack.places(mouse, start)[0], stack.cards[0].photo);
        let end = stack.places(mouse, start + Duration::from_millis(466));
        assert_eq!(end[0].origin, point(px(58.0), px(68.0)));
        assert_eq!(end[2].origin, point(px(74.0), px(84.0)));
        assert_eq!(end[0].size, size(px(96.0), px(48.0)));
        assert_eq!(stack.count_opacity(start + Duration::from_millis(500)), 0.0);
        assert_eq!(stack.count_opacity(start + Duration::from_millis(800)), 1.0);
    }

    #[test]
    fn single_item_follows_the_hand() {
        let now = Instant::now();
        let mouse = point(px(50.0), px(60.0));
        assert_eq!(
            stack(1, None).places(mouse, now)[0].origin,
            point(px(58.0), px(68.0))
        );
    }
}
