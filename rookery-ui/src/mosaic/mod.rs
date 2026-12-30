mod actions;
mod announcements;
mod arrangement;
mod columns;
mod dragged;
mod gestures;
mod live;
mod marquee;
mod menu;
mod motions;
mod painting;
mod position;
mod preload;
mod stack;
mod transitions;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, MouseButton, ParentElement, Pixels, Point, Render, Role, SharedString,
    Size, StatefulInteractiveElement, Styled, Task, Window, canvas, div,
};
use rookery_tokens::{Color, curve, radius, space};

pub use arrangement::{Captions, ViewMode};
pub use columns::ListColumn;
pub use dragged::DraggedItems;
pub use live::LiveCard;
pub use menu::OpenItemMenu;

use crate::appearance::ThemeExt;
use crate::control::{focus_visible, inner_outline, ring_color};
use crate::editor::SelectAll;
use crate::icon::Icon;
use crate::image::{self, Thumbnail};
use crate::motion::clock::{now, on_beat, on_next_frame, still};
use crate::motion::playback::Timeline;
use crate::picture::Picture;
use crate::placeholder_card::PlaceholderGrid;
use crate::preview::Photo;
use crate::scale::{UiScale, scaled};
use crate::scroll_bar::{ScrollBar, ScrollMetrics};
use crate::selection::{Choice, Selection};
use crate::tile_layout::TileRect;

use actions::{ActionOwner, Actions, actions_layer, badge_only};
use announcements::{AnnouncedList, announce, listen_for_clicks};
use arrangement::{Arrangement, MARGIN, Slot, Viewport, column_at};
use columns::header;
use dragged::Drag;
use gestures::{Pressed, listen_for_marquee};
use live::{Live, LiveContent, LivePainting};
use marquee::Marquee;
use motions::{Arrivals, Leaving, Transition};
use painting::{
    ItemPainting, SelectionMark, Wording, format, paint_item, paint_marquee, underline_row, write,
};
use position::Anchor;
use preload::Preload;
use transitions::Leftovers;

const CONTEXT: &str = "Mosaic";
const INITIAL_COLUMN: f32 = 180.0;
const MIN_COLUMN: f32 = 120.0;
const MAX_COLUMN: f32 = 320.0;
const OPENS_PER_BATCH: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub width: f32,
    pub height: f32,
    pub color: Color,
}

pub trait TileSource: Send + Sync + 'static {
    fn total(&self) -> usize;
    fn tile(&self, index: usize) -> Tile;
    fn thumbnail(&self, index: usize) -> Option<Vec<u8>>;

    fn name(&self, index: usize) -> String {
        format!("Item {}", index + 1)
    }

    fn format(&self, _index: usize) -> String {
        String::new()
    }

    fn badge(&self, _index: usize) -> Option<String> {
        None
    }

    fn data(&self, _index: usize, _column: usize) -> String {
        String::new()
    }

    fn icon(&self, _index: usize) -> Option<Icon> {
        None
    }
}

pub(crate) fn register(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-a", SelectAll, Some(CONTEXT))]);
    cx.bind_keys(menu::keys());
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MosaicEvent {
    SelectionChanged,
    Opened(usize),
    PreviewRequested(usize),
    MenuRequested(Point<Pixels>),
}

type Paths = Rc<dyn Fn(&Selection, &mut App) -> Vec<PathBuf>>;

enum ImageState {
    Opening { _task: Task<()> },
    Ready(Thumbnail),
    Missing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileCount {
    pub visible: usize,
    pub visible_ready: usize,
    pub in_memory: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    index: usize,
    photo: Bounds<Pixels>,
    item: Bounds<Pixels>,
}

struct PaintFrame {
    paintings: Vec<ItemPainting>,
    marquee: Option<Bounds<Pixels>>,
    live: Option<LivePainting>,
}

pub struct Mosaic {
    source: Arc<dyn TileSource>,
    generation: usize,
    arrangement: Option<Arrangement>,
    view: ViewMode,
    caption: Captions,
    columns: Vec<ListColumn>,
    anchor: Option<Anchor>,
    to_reveal: Option<usize>,
    images: HashMap<usize, ImageState>,
    without_image: HashSet<usize>,
    leftovers: Option<Leftovers>,
    to_release: Vec<Thumbnail>,
    seen: Vec<Seen>,
    arrivals: Arrivals,
    preload: Preload,
    rest: Task<()>,
    landings: HashMap<usize, Timeline>,
    transition: Option<Transition>,
    leaving: Option<Leaving>,
    marquee: Option<Marquee>,
    wait: Option<SharedString>,
    queue: VecDeque<usize>,
    min_column: f32,
    corner: Point<Pixels>,
    area: Bounds<Pixels>,
    scale: UiScale,
    window_height: f64,
    scroll_offset: f64,
    count: TileCount,
    first_visible: Option<usize>,
    choice: Choice,
    drag: Option<Drag>,
    pressed: Option<Pressed>,
    paths: Option<Paths>,
    actions: Option<Actions>,
    mouse: Option<Point<Pixels>>,
    highlighted: Option<usize>,
    focus: FocusHandle,
    action_bar_focus: FocusHandle,
    action_focus: Option<FocusHandle>,
    acting: bool,
    first_click: Option<ActionOwner>,
    live_content: Option<LiveContent>,
    live: Option<Live>,
}

impl EventEmitter<MosaicEvent> for Mosaic {}

impl Focusable for Mosaic {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Mosaic {
    pub fn new(source: Arc<dyn TileSource>, cx: &mut Context<Self>) -> Self {
        Self {
            source,
            generation: 0,
            arrangement: None,
            view: ViewMode::default(),
            caption: Captions::default(),
            columns: Vec::new(),
            anchor: None,
            to_reveal: None,
            images: HashMap::new(),
            without_image: HashSet::new(),
            leftovers: None,
            to_release: Vec::new(),
            seen: Vec::new(),
            arrivals: Arrivals::default(),
            preload: Preload::default(),
            rest: Task::ready(()),
            landings: HashMap::new(),
            transition: None,
            leaving: None,
            marquee: None,
            wait: None,
            queue: VecDeque::new(),
            min_column: INITIAL_COLUMN,
            corner: Point::default(),
            area: Bounds::default(),
            scale: UiScale::default(),
            window_height: 0.0,
            scroll_offset: 0.0,
            count: TileCount::default(),
            first_visible: None,
            choice: Choice::default(),
            drag: None,
            pressed: None,
            paths: None,
            actions: None,
            mouse: None,
            highlighted: None,
            focus: cx.focus_handle().tab_stop(true),
            action_bar_focus: cx.focus_handle(),
            action_focus: None,
            acting: false,
            first_click: None,
            live_content: None,
            live: None,
        }
    }

    pub fn drag_files(
        mut self,
        paths: impl Fn(&Selection, &mut App) -> Vec<PathBuf> + 'static,
    ) -> Self {
        self.paths = Some(Rc::new(paths));
        self
    }

    pub fn set_column_width(&mut self, min_width: f32, cx: &mut Context<Self>) {
        self.min_column = min_width.clamp(MIN_COLUMN, MAX_COLUMN);
        self.rebuild_layout(cx);
    }

    pub fn column_width(&self) -> f32 {
        self.min_column
    }

    fn rebuild_layout(&mut self, cx: &mut Context<Self>) {
        self.set_anchor();
        self.arrangement = None;
        cx.notify();
    }

    pub fn view(&self) -> ViewMode {
        self.view
    }

    pub fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        if view != self.view {
            self.set_anchor();
            self.keep_selected_in_sight();
            self.view = view;
            self.form(Rc::new(Some), Duration::ZERO, cx);
            self.rebuild_layout(cx);
        }
    }

    pub fn show_captions(&mut self, caption: Captions, cx: &mut Context<Self>) {
        if caption != self.caption {
            self.caption = caption;
            self.rebuild_layout(cx);
        }
    }

    pub fn show_waiting(&mut self, phrase: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.wait = Some(phrase.into());
        self.live = None;
        cx.notify();
    }

    pub fn selection(&self) -> &Selection {
        self.choice.selection()
    }

    pub fn set_selection(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.select(cx, |choice| choice.replace(selection));
    }

    pub fn reveal(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(position) = self.position_to_reveal(index) {
            self.scroll_to(position, cx);
        }
        self.to_reveal = Some(index);
        cx.notify();
    }

    fn position_to_reveal(&self, index: usize) -> Option<f64> {
        let arrangement = self.arrangement.as_ref()?;
        self.position_showing(index, arrangement, self.scroll_offset)
    }

    fn select(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Choice)) {
        let before = self.choice.selection().clone();
        change(&mut self.choice);
        if *self.choice.selection() != before {
            let choice = &self.choice;
            self.landings
                .retain(|index, _| choice.selection().contains(*index));
            cx.emit(MosaicEvent::SelectionChanged);
        }
        if let Some(drag) = &self.drag {
            drag.follow(self.choice.selection(), self.generation);
        }
        cx.notify();
    }

    fn focused(&self) -> Option<usize> {
        self.choice
            .focused()
            .filter(|index| self.selection().contains(*index))
    }

    fn area_has_the_focus(&self, window: &Window) -> bool {
        focus_visible(&self.focus, window) && self.focused().is_none()
    }

    fn ready(&self, index: usize) -> Option<Thumbnail> {
        match self.images.get(&index) {
            Some(ImageState::Ready(image)) => Some(image.clone()),
            Some(ImageState::Opening { .. } | ImageState::Missing) | None => None,
        }
    }

    fn has_its_picture(&self, index: usize) -> bool {
        self.ready(index).is_some() || self.without_image.contains(&index)
    }

    fn picture(&self, index: usize) -> Picture {
        match self.ready(index) {
            Some(image) => Picture::Image(image),
            None if self.without_image.contains(&index) => self
                .source
                .icon(index)
                .map_or(Picture::Color, Picture::Icon),
            None => Picture::Color,
        }
    }

    pub fn photo(&self, index: usize) -> Option<Photo> {
        let place = self.photo_of(index)?;
        let tile = self.source.tile(index);
        let photo = Photo::new(
            self.source.name(index),
            tile.color,
            place,
            tile.height / tile.width,
        );
        Some(match self.ready(index) {
            Some(image) => photo.with_thumbnail(image),
            None => photo,
        })
    }

    pub fn count(&self) -> TileCount {
        self.count
    }

    pub fn scroll_to(&mut self, position: f64, cx: &mut Context<Self>) {
        self.to_reveal = None;
        let waits_for_the_draw = self.arrangement.is_none();
        let end = if waits_for_the_draw {
            f64::MAX
        } else {
            self.drawn_end()
        };
        let new = position.clamp(0.0, end);
        if waits_for_the_draw || new != self.scroll_offset {
            self.preload.scrolled(self.scroll_offset, new, now(cx));
            self.scroll_offset = new;
            self.anchor = None;
            self.arrivals.scrolled(now(cx));
            self.release_when_still(cx);
            cx.notify();
        }
    }

    fn release_when_still(&mut self, cx: &mut Context<Self>) {
        self.rest = cx.spawn(async move |mosaic, cx| {
            cx.background_executor().timer(preload::REST_DELAY).await;
            let _window_closed = mosaic.update(cx, |_, cx| cx.notify());
        });
    }

    fn prepare_frame(
        &mut self,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaintFrame {
        self.measure(area.size);
        self.apply_reveal();
        self.corner = area.origin;
        self.area = area;
        self.follow_marquee(window, cx);
        self.finish_motions(cx);
        let Some(arrangement) = &self.arrangement else {
            return PaintFrame {
                paintings: Vec::new(),
                marquee: None,
                live: None,
            };
        };
        let start = self.scroll_offset - MARGIN;
        let end = start + self.window_height;
        let range = self.preload.range(start..end, now(cx));
        let mut visible: Vec<TileRect> = arrangement.layout.in_range(start..end).collect();
        visible.sort_unstable_by_key(|place| place.index);
        let nearby: Vec<usize> = arrangement
            .layout
            .in_range(range)
            .map(|place| place.index)
            .collect();
        self.reuse_leftovers(&nearby);
        self.release_leftovers(window);
        self.release_distant(&nearby, window);
        self.queue = visible
            .iter()
            .map(|place| place.index)
            .chain(nearby)
            .collect();
        self.open_from_queue(cx);
        self.first_visible = visible.first().map(|place| place.index);
        self.set_highlight(&visible, window, cx);
        let paintings = self.paint_visible(&visible, window, cx);
        self.count = TileCount {
            visible: paintings.len(),
            visible_ready: paintings
                .iter()
                .filter(|painting| self.has_its_picture(painting.index))
                .count(),
            in_memory: self.images.len(),
        };
        self.note_seen(&paintings);
        self.drop_live_if_the_card_moved(window, cx);
        PaintFrame {
            paintings,
            marquee: self
                .marquee
                .as_ref()
                .map(|marquee| marquee.frame(self.corner, self.scroll_offset)),
            live: None,
        }
    }

    fn follow_text_size(&mut self, window: &mut Window) {
        let scale = UiScale::of(window);
        if scale == self.scale {
            return;
        }
        self.set_anchor();
        self.keep_selected_in_sight();
        self.scale = scale;
        if self.arrangement.is_some() {
            self.measure(self.area.size);
        }
        on_next_frame(window);
    }

    fn measure(&mut self, area: Size<Pixels>) {
        self.window_height = f64::from(self.scale.points(area.height));
        let ready = self
            .arrangement
            .as_ref()
            .is_some_and(|before| (before.width, before.scale) == (area.width, self.scale));
        if !ready {
            self.arrange(area.width);
        }
        self.scroll_offset = self.scroll_offset.min(self.drawn_end());
    }

    fn apply_reveal(&mut self) {
        let position = self
            .to_reveal
            .take()
            .and_then(|index| self.position_to_reveal(index));
        if let Some(position) = position
            && position != self.scroll_offset
        {
            self.scroll_offset = position;
            self.anchor = None;
        }
    }

    fn arrange(&mut self, width: Pixels) {
        let arrangement = self.arrangement_in(width);
        self.scroll_offset = self.resting_place(&arrangement);
        self.arrangement = Some(arrangement);
    }

    fn arrangement_in(&self, width: Pixels) -> Arrangement {
        Arrangement::new(
            self.source.as_ref(),
            width,
            self.scale,
            column_at(self.min_column, self.scale),
            self.view,
            self.caption,
        )
    }

    fn note_seen(&mut self, paintings: &[ItemPainting]) {
        self.seen = match &self.leaving {
            Some(leaving) if leaving.hides_new => leaving
                .ghosts
                .iter()
                .filter_map(|ghost| {
                    Some(Seen {
                        index: ghost.new_index?,
                        photo: ghost.photo,
                        item: ghost.item,
                    })
                })
                .collect(),
            _ => paintings
                .iter()
                .map(|painting| Seen {
                    index: painting.index,
                    photo: painting.slot.photo,
                    item: painting.slot.item,
                })
                .collect(),
        };
    }

    fn release_distant(&mut self, nearby: &[usize], window: &mut Window) {
        let distant = self.images.extract_if(|index, _| !nearby.contains(index));
        for (_, image) in distant {
            if let ImageState::Ready(image) = image {
                let _already_gone = window.drop_image(image.plate);
            }
        }
        self.without_image.retain(|index| nearby.contains(index));
    }

    fn open_from_queue(&mut self, cx: &mut Context<Self>) {
        let mut opening = self
            .images
            .values()
            .filter(|image| matches!(image, ImageState::Opening { .. }))
            .count();
        while opening < OPENS_PER_BATCH
            && let Some(index) = self.queue.pop_front()
        {
            if !self.images.contains_key(&index) {
                let task = self.open(index, cx);
                self.images
                    .insert(index, ImageState::Opening { _task: task });
                opening += 1;
            }
        }
    }

    fn open(&self, index: usize, cx: &mut Context<Self>) -> Task<()> {
        let source = Arc::clone(&self.source);
        let read = cx
            .background_executor()
            .spawn(async move { image::open(&source.thumbnail(index)?) });
        cx.spawn(async move |mosaic, cx| {
            let image = read.await;
            let _window_closed = mosaic.update(cx, |mosaic, cx| {
                let arrived = mosaic.receive_image(index, image);
                let in_view = mosaic.seen.iter().any(|seen_item| seen_item.index == index);
                if arrived && in_view && !still(cx) {
                    mosaic.arrivals.arrive(index, now(cx));
                }
                mosaic.open_from_queue(cx);
                cx.notify();
            });
        })
    }

    fn receive_image(&mut self, index: usize, image: Option<Thumbnail>) -> bool {
        let had_an_icon = matches!(self.picture(index), Picture::Icon(_));
        let state = match image {
            Some(image) => {
                self.without_image.remove(&index);
                ImageState::Ready(image)
            }
            None => {
                self.without_image.insert(index);
                ImageState::Missing
            }
        };
        self.images.insert(index, state);
        match self.picture(index) {
            Picture::Image(_) => true,
            Picture::Icon(_) => !had_an_icon,
            Picture::Color => false,
        }
    }

    fn paint_visible(
        &mut self,
        visible: &[TileRect],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<ItemPainting> {
        let now = now(cx);
        visible
            .iter()
            .enumerate()
            .filter_map(|(turn, place)| self.painting(turn, place, now, window, cx))
            .collect()
    }

    fn painting(
        &mut self,
        turn: usize,
        place: &TileRect,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<ItemPainting> {
        let index = place.index;
        let tile = self.source.tile(index);
        let arrangement = self.arrangement.as_ref()?;
        let viewport = Viewport {
            area: self.area,
            scroll: self.scroll_offset,
        };
        let ratio = tile.height / tile.width;
        let new = arrangement.slot(place, ratio, viewport);
        let slot = match &self.transition {
            Some(transition) if !transition.visible_count(index, turn, now) => return None,
            Some(transition) => transition.slot((index, turn), new, ratio, self.scale, now),
            None => new,
        };
        let mark = if self.selection().contains(index) {
            SelectionMark::Selected
        } else {
            SelectionMark::NoneYet
        };
        let landing = self
            .landings
            .get(&index)
            .map_or(1.0, |timeline| timeline.progress(curve::EASE_OUT, now));
        let arrival = self
            .transition
            .as_ref()
            .map_or(1.0, |transition| transition.text_opacity(turn, now));
        let width = arrangement.row_width();
        let data = self.data(index, width, window.is_a11y_active());
        let text = (arrangement.has_text() && arrival > 0.0).then(|| {
            let wording = self.wording(index, &data, width, cx);
            let place = arrangement.text_bounds(&Slot { ..slot });
            let mut text = write(wording, arrangement.view, mark, arrival, cx);
            text.prepaint_as_root(place.origin, place.size.map(Into::into), window, cx);
            text
        });
        let badge = (arrangement.shows_badge() && arrival > 0.0 && self.highlighted != Some(index))
            .then(|| self.source.badge(index))
            .flatten()
            .map(|describe| {
                let mut badge = badge_only(describe, arrival, cx);
                let photo = slot.photo;
                badge.prepaint_as_root(photo.origin, photo.size.map(Into::into), window, cx);
                badge
            });
        Some(ItemPainting {
            index,
            slot,
            color: tile.color,
            picture: self.picture(index),
            mark,
            opening: self.arrivals.progress(index, now),
            landing,
            data,
            text,
            badge,
        })
    }

    fn wording(&self, index: usize, data: &[SharedString], width: Pixels, cx: &App) -> Wording {
        let name = self.source.name(index).into();
        if self.in_columns() {
            Wording {
                name,
                beside: self.cells(data, width, cx),
                gap: columns::GAP,
            }
        } else {
            Wording {
                name,
                beside: vec![format(self.source.format(index), cx)],
                gap: space::S8,
            }
        }
    }

    fn next_beat(&self, now: Instant) -> Option<Instant> {
        let from_landings = self
            .landings
            .values()
            .filter_map(|timeline| timeline.next_tick(now));
        let from_leaving = self
            .leaving
            .iter()
            .map(|leaving| leaving.timeline.next_tick(now).unwrap_or(now));
        let from_change = self
            .transition
            .iter()
            .map(|transition| transition.since.max(now));
        from_landings
            .chain(from_leaving)
            .chain(from_change)
            .chain(self.arrivals.next_tick(now))
            .min()
    }
}

impl Render for Mosaic {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_text_size(window);
        let frame = div().relative().size_full().overflow_hidden();
        let announced = AnnouncedList::default();
        let to_announce = Rc::clone(&announced);
        let area = div()
            .id("mosaic")
            .key_context(CONTEXT)
            .role(Role::ListBox)
            .aria_label("Items")
            .a11y_synthetic_children(move |tree| {
                tree.parent_node().set_multiselectable();
                for announced_item in announced.borrow_mut().iter_mut() {
                    let key = tree.synthetic_node_id(announced_item.index);
                    if tree.push_child(key, announced_item.node.clone()) {
                        announced_item.key = Some(key);
                    }
                }
            })
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::on_wheel))
            .on_mouse_move(cx.listener(Self::mouse_over))
            .on_hover(cx.listener(Self::on_enter_or_leave))
            .on_pinch(cx.listener(Self::pinch))
            .on_key_down(cx.listener(Self::press_key))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::on_close))
            .on_action(cx.listener(Self::on_menu_key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::request_menu))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release));
        if let Some(phrase) = self.wait.clone() {
            let column = column_at(self.min_column, self.scale);
            let wait = PlaceholderGrid::new("waiting", column, phrase);
            let wait = match self.view {
                ViewMode::Grid => wait.in_squares(),
                ViewMode::Mosaic | ViewMode::List => wait,
            };
            return frame.child(area.child(wait));
        }
        let mosaic = cx.entity();
        let scroll = ScrollMetrics {
            position: self.scroll_offset,
            visible: self.window_height,
            total: self.window_height + self.drawn_end(),
        };
        let bar = ScrollBar::new("scroll", scroll)
            .on_scroll(cx.processor(|mosaic, position: f64, _, cx| mosaic.scroll_to(position, cx)));
        let in_columns = self.in_columns();
        let tucked = if in_columns { -space::S12 } else { 0.0 };
        let items = div()
            .absolute()
            .inset_0()
            .top(scaled(tucked))
            .child(mosaic_canvas(mosaic.clone(), to_announce));
        let area = self
            .with_drag(area, cx)
            .flex()
            .flex_col()
            .children(in_columns.then(|| header(mosaic.clone())))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(items)
                    .child(bar),
            );
        let outline = self
            .area_has_the_focus(window)
            .then(|| inner_outline(radius::CONTROL, ring_color(window, cx)));
        frame
            .child(area)
            .children(self.actions.is_some().then(|| actions_layer(mosaic)))
            .children(outline)
    }
}

fn mosaic_canvas(mosaic: Entity<Mosaic>, announced: AnnouncedList) -> impl IntoElement {
    let (to_paint, to_announce) = (mosaic.clone(), Rc::clone(&announced));
    canvas(
        move |area, window, cx| {
            let mut paint_frame =
                mosaic.update(cx, |mosaic, cx| mosaic.prepare_frame(area, window, cx));
            paint_frame.live = live::lay_out(&mosaic, window, cx);
            let current = announce(&mosaic, &paint_frame.paintings, &to_announce, window, cx);
            (paint_frame, current)
        },
        move |_, (paint_frame, current), window, cx| {
            paint(&to_paint, paint_frame, window, cx);
            if let Some(mut current) = current {
                current.paint(window, cx);
            }
            listen_for_clicks(&to_paint, &announced.borrow(), window);
            listen_for_marquee(&to_paint, window, cx);
            request_frames(&to_paint, window, cx);
        },
    )
    .size_full()
}

fn request_frames(mosaic: &Entity<Mosaic>, window: &mut Window, cx: &App) {
    let (sliding, next_tick) = {
        let (mosaic, now) = (mosaic.read(cx), now(cx));
        let sliding = mosaic
            .transition
            .as_ref()
            .is_some_and(|transition| now >= transition.since);
        (sliding, mosaic.next_beat(now))
    };
    on_beat(next_tick, window, cx);
    if sliding {
        on_next_frame(window);
    }
}

fn paint(mosaic: &Entity<Mosaic>, mut paint_frame: PaintFrame, window: &mut Window, cx: &mut App) {
    let (now, gray) = (now(cx), cx.theme().background.control);
    let mosaic = mosaic.read(cx);
    let (view, in_columns) = (mosaic.view, mosaic.in_columns());
    if let Some(leaving) = &mosaic.leaving {
        leaving.paint(mosaic.scroll_offset, gray, now, window, cx);
        if leaving.hides_new {
            return;
        }
    }
    for mut painting in paint_frame.paintings {
        if in_columns && painting.text.is_some() {
            underline_row(painting.slot.item, window, cx);
        }
        let live = paint_frame
            .live
            .take_if(|live| live.index == painting.index);
        paint_item(&painting, live, view, window, cx);
        for overlay in [&mut painting.text, &mut painting.badge]
            .into_iter()
            .flatten()
        {
            overlay.paint(window, cx);
        }
    }
    if let Some(frame) = paint_frame.marquee {
        paint_marquee(frame, window, cx);
    }
}
