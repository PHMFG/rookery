use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, AnyView, App, Bounds, ContentMask, Context, Entity, EntityId, IntoElement,
    MouseMoveEvent, Pixels, Point, Size, Task, WeakEntity, Window,
};

use super::Mosaic;
use super::arrangement::ViewMode;
use crate::appearance::ThemeExt;
use crate::card_frame::round_corners;
use crate::motion::clock::{on_next_frame, still};

const POINTER_REST: Duration = Duration::from_millis(200);

pub(super) type LiveContent = Rc<dyn Fn(usize, LiveCard, &mut App) -> Option<AnyView>>;

#[derive(Clone)]
pub struct LiveCard {
    ready: Rc<Cell<bool>>,
    mosaic: EntityId,
}

impl LiveCard {
    pub fn ready(&self, cx: &mut App) {
        if !self.ready.replace(true) {
            cx.notify(self.mosaic);
        }
    }
}

enum Stage {
    Resting { _wait: Task<()> },
    WithoutContent,
    Alive { view: AnyView, card: LiveCard },
}

pub(super) struct Live {
    index: usize,
    generation: usize,
    photo: Bounds<Pixels>,
    stage: Stage,
}

impl Live {
    fn is_resting(&self) -> bool {
        matches!(self.stage, Stage::Resting { .. })
    }
}

pub(super) struct LivePainting {
    pub index: usize,
    content: AnyElement,
    card: LiveCard,
}

impl LivePainting {
    pub fn paint(
        &mut self,
        photo: Bounds<Pixels>,
        radius: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let shown = self.card.ready.get();
        let mask = if shown { photo } else { nothing_of(photo) };
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            self.content.paint(window, cx);
            round_corners(photo, radius, cx.theme().background.panel, window);
        });
        if self.card.ready.get() && !shown {
            on_next_frame(window);
        }
        shown
    }
}

fn nothing_of(photo: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(photo.origin, Size::default())
}

impl Mosaic {
    pub fn with_live_cards(
        mut self,
        content: impl Fn(usize, LiveCard, &mut App) -> Option<AnyView> + 'static,
    ) -> Self {
        self.live_content = Some(Rc::new(content));
        self
    }

    pub(super) fn follow_pointer(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if self.live_content.is_none() {
            return;
        }
        let under = self.item_under(event.position);
        let already_asked = |live: &Live| Some(live.index) == under && !live.is_resting();
        if self.live.as_ref().is_some_and(already_asked) {
            return;
        }
        self.drop_live(cx);
        if event.pressed_button.is_none()
            && let Some(index) = under
        {
            self.wait_for_rest(index, cx);
        }
    }

    pub(super) fn pointer_left(&mut self, cx: &mut Context<Self>) {
        if self.pressed.is_none() {
            self.drop_live(cx);
        }
    }

    pub(super) fn pointer_released(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let under = self.item_under(position);
        if self
            .live
            .as_ref()
            .is_some_and(|live| Some(live.index) != under)
        {
            self.drop_live(cx);
        }
    }

    pub(super) fn drop_live(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.take()
            && !live.is_resting()
        {
            cx.notify();
        }
    }

    pub(super) fn drop_live_if_the_card_moved(&mut self, window: &Window, cx: &App) {
        let live = self.live.take();
        self.live = live.filter(|live| self.stays_alive(live, window, cx));
    }

    fn stays_alive(&self, live: &Live, window: &Window, cx: &App) -> bool {
        live.generation == self.generation
            && self.shows_live_cards(cx)
            && self.photo_of(live.index) == Some(live.photo)
            && self.item_under(window.mouse_position()) == Some(live.index)
    }

    fn wait_for_rest(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(photo) = self.photo_of(index) else {
            return;
        };
        if !self.shows_live_cards(cx) || still(cx) {
            return;
        }
        let wait = cx.spawn(async move |mosaic, cx| {
            cx.background_executor().timer(POINTER_REST).await;
            cx.update(|cx| ask_for_content(&mosaic, cx));
        });
        self.live = Some(Live {
            index,
            generation: self.generation,
            photo,
            stage: Stage::Resting { _wait: wait },
        });
    }

    fn receive_content(
        &mut self,
        content: Option<AnyView>,
        card: LiveCard,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = &mut self.live {
            live.stage = match content {
                Some(view) => Stage::Alive { view, card },
                None => Stage::WithoutContent,
            };
            cx.notify();
        }
    }

    fn shows_live_cards(&self, cx: &App) -> bool {
        self.view != ViewMode::List
            && self.wait.is_none()
            && self.transition.is_none()
            && self.leaving.is_none()
            && self.marquee.is_none()
            && !cx.has_active_drag()
    }

    fn item_under(&self, position: Point<Pixels>) -> Option<usize> {
        self.item_at(position)
            .filter(|_| self.area.contains(&position))
    }

    pub(super) fn photo_of(&self, index: usize) -> Option<Bounds<Pixels>> {
        self.seen
            .iter()
            .find(|seen_item| seen_item.index == index)
            .map(|seen_item| seen_item.photo)
    }
}

fn ask_for_content(mosaic: &WeakEntity<Mosaic>, cx: &mut App) {
    let Some(mosaic) = mosaic.upgrade() else {
        return;
    };
    let waiting = mosaic.read(cx);
    let (Some(live), Some(content)) = (&waiting.live, waiting.live_content.clone()) else {
        return;
    };
    let index = live.index;
    let card = LiveCard {
        ready: Rc::default(),
        mosaic: mosaic.entity_id(),
    };
    let content = content(index, card.clone(), cx);
    mosaic.update(cx, |mosaic, cx| mosaic.receive_content(content, card, cx));
}

pub(super) fn lay_out(
    mosaic: &Entity<Mosaic>,
    window: &mut Window,
    cx: &mut App,
) -> Option<LivePainting> {
    let live = mosaic.read(cx).live.as_ref()?;
    let Stage::Alive { view, card } = &live.stage else {
        return None;
    };
    let (index, photo, card) = (live.index, live.photo, card.clone());
    let mut content = view.clone().into_any_element();
    let mask = ContentMask {
        bounds: nothing_of(photo),
    };
    window.with_content_mask(Some(mask), |window| {
        content.prepaint_as_root(photo.origin, photo.size.map(Into::into), window, cx);
    });
    Some(LivePainting {
        index,
        content,
        card,
    })
}
