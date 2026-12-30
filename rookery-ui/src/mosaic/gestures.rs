use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Div, Entity, ExternalDragPayload, FileDragPaths, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point,
    ScrollEvent, Stateful, StatefulInteractiveElement, Window,
};
use rookery_tokens::{duration, space};

use super::arrangement::MARGIN;
use super::dragged::{Drag, DraggedItems};
use super::marquee::Marquee;
use super::stack::{CARDS_IN_STACK, DraggedCard, Stack};
use super::{MAX_COLUMN, MIN_COLUMN, Mosaic, MosaicEvent, Seen};
use crate::editor::SelectAll;
use crate::keyboard::Close;
use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::playback::Timeline;
use crate::scale::UiScale;
use crate::selection::{Choice, Selection};
use crate::tile_layout::ArrowDirection;

const WHEEL_LINE: f32 = 40.0;
const PAGE_CONTENT: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OnDrop {
    Nothing,
    SelectOnly(usize),
    Remove(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pressed {
    index: usize,
    on_drop: OnDrop,
}

impl Mosaic {
    pub(super) fn land_on(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Choice),
    ) {
        let was_selected = self.selection().contains(index);
        self.select(cx, change);
        if !was_selected && !still(cx) {
            self.landings
                .insert(index, Timeline::new(duration::SWAP, now(cx)));
        }
    }

    pub(super) fn item_at(&self, point: Point<Pixels>) -> Option<usize> {
        if self.transition.is_some() || self.leaving.is_some() {
            return self
                .seen
                .iter()
                .find(|seen_item| seen_item.item.contains(&point))
                .map(|seen_item| seen_item.index);
        }
        let layout = &self.arrangement.as_ref()?.layout;
        let inside = point - self.corner;
        let x = self.scale.points(inside.x) - space::S12;
        let y = f64::from(self.scale.points(inside.y)) - MARGIN + self.scroll_offset;
        layout.at_point(x, y).map(|place| place.index)
    }

    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = event.modifiers;
        let Some(index) = self.item_at(event.position) else {
            if !keys.platform && !keys.shift {
                self.set_selection(Selection::none(), cx);
            }
            let before = self.selection().clone();
            self.marquee = Some(Marquee::new(
                event.position,
                self.corner,
                self.scroll_offset,
                before,
                self.scale,
            ));
            return;
        };
        if event.click_count == 2 {
            if self.first_click.is_none() {
                self.drop_live(cx);
                cx.emit(MosaicEvent::Opened(index));
            }
            return;
        }
        self.first_click = None;
        let selected = self.selection().contains(index);
        let on_drop = match (keys.shift, keys.platform, selected) {
            (true, _, _) => {
                self.select(cx, |choice| choice.extend_to(index));
                OnDrop::Nothing
            }
            (false, true, true) => OnDrop::Remove(index),
            (false, true, false) => {
                self.land_on(index, cx, |choice| choice.add(index));
                OnDrop::Nothing
            }
            (false, false, true) => OnDrop::SelectOnly(index),
            (false, false, false) => {
                self.land_on(index, cx, |choice| choice.only(index));
                OnDrop::Nothing
            }
        };
        self.pressed = Some(Pressed { index, on_drop });
        cx.notify();
    }

    pub(super) fn release(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pointer_released(event.position, cx);
        if self.marquee.take().is_some() {
            cx.notify();
        }
        match self.pressed.take().map(|pressed| pressed.on_drop) {
            Some(OnDrop::SelectOnly(index)) => {
                self.select(cx, |choice| choice.only(index));
            }
            Some(OnDrop::Remove(index)) => self.select(cx, |choice| choice.remove(index)),
            Some(OnDrop::Nothing) => cx.notify(),
            None => {}
        }
    }

    pub(super) fn request_menu(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.item_at(event.position) else {
            return;
        };
        if !self.selection().contains(index) {
            self.select(cx, |choice| choice.only(index));
        }
        cx.emit(MosaicEvent::MenuRequested(event.position));
    }

    pub(super) fn press_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        if keys.modifiers.platform || keys.modifiers.control || keys.modifiers.alt {
            return;
        }
        let last = self.source.total().checked_sub(1);
        let destination = match keys.key.as_str() {
            "up" => self.beside(ArrowDirection::Above),
            "down" => self.beside(ArrowDirection::Below),
            "left" => self.beside(ArrowDirection::Left),
            "right" => self.beside(ArrowDirection::Right),
            "home" => last.map(|_| 0),
            "end" => last,
            "pagedown" => return self.turn_page(1.0, cx),
            "pageup" => return self.turn_page(-1.0, cx),
            "enter" | "space" if event.is_held => return cx.stop_propagation(),
            "enter" => return self.emit_from_focus(MosaicEvent::Opened, cx),
            "space" => return self.emit_from_focus(MosaicEvent::PreviewRequested, cx),
            _ => return,
        };
        cx.stop_propagation();
        let Some(destination) = destination else {
            return;
        };
        if keys.modifiers.shift {
            self.select(cx, |choice| choice.extend_to(destination));
        } else {
            self.land_on(destination, cx, |choice| choice.only(destination));
        }
        self.reveal(destination, cx);
    }

    fn beside(&self, direction: ArrowDirection) -> Option<usize> {
        let Some(current) = self.choice.focused() else {
            return self.first_visible;
        };
        self.arrangement
            .as_ref()?
            .layout
            .neighbor(current, direction)
    }

    fn turn_page(&mut self, direction: f64, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let step = self.window_height * PAGE_CONTENT * direction;
        self.scroll_to(self.scroll_offset() + step, cx);
    }

    pub(super) fn pinch(
        &mut self,
        event: &PinchEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = self.min_column * (1.0 + event.delta);
        if new.clamp(MIN_COLUMN, MAX_COLUMN) != self.min_column {
            self.set_column_width(new, cx);
        }
    }

    fn emit_from_focus(&mut self, event: fn(usize) -> MosaicEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some(index) = self.focused() {
            self.drop_live(cx);
            cx.emit(event(index));
        }
    }

    pub(super) fn select_all(
        &mut self,
        _: &SelectAll,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_selection(Selection::from_range(0..self.source.total()), cx);
    }

    pub(super) fn on_close(&mut self, _: &Close, _window: &mut Window, cx: &mut Context<Self>) {
        if self.selection().is_empty() {
            cx.propagate();
        } else {
            self.set_selection(Selection::none(), cx);
        }
    }

    pub(super) fn on_wheel(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scale = UiScale::of(window);
        let step = event.delta.pixel_delta(scale.draw(WHEEL_LINE)).y;
        self.scroll_to(self.scroll_offset() - f64::from(scale.points(step)), cx);
    }

    pub(super) fn follow_marquee(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(marquee) = &self.marquee else {
            return;
        };
        let step = marquee.edge_step(self.area);
        if step != 0.0 {
            self.scroll_to(self.scroll_offset() + step, cx);
            self.select_in_marquee(cx);
            on_next_frame(window);
        }
    }

    fn drag_marquee(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(marquee) = &mut self.marquee {
            marquee.point = point;
            self.select_in_marquee(cx);
        }
    }

    fn select_in_marquee(&mut self, cx: &mut Context<Self>) {
        let (Some(marquee), Some(arrangement)) = (&self.marquee, &self.arrangement) else {
            return;
        };
        let selected = marquee.selected(&arrangement.layout, self.corner, self.scroll_offset);
        self.set_selection(selected, cx);
    }

    pub(super) fn with_drag(
        &mut self,
        area: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let area = remember_press_point(area);
        if self.pressed.is_none() || self.selection().is_empty() {
            return area;
        }
        let mosaic = cx.entity();
        let drag = Drag::new(self.selection().clone(), self.generation);
        let items = drag.items();
        self.drag = Some(drag);
        area.on_drag(items, move |items, _, _, cx| {
            let count = items.selection().len();
            let stack = mosaic.update(cx, |mosaic, cx| {
                let stack = mosaic.stack_up(count, cx);
                mosaic.pressed = None;
                stack
            });
            cx.new(|_| stack)
        })
        .when_some(self.paths.clone(), |area, paths| {
            area.external_drag_payload(move |items: &DraggedItems, _, cx| {
                let selection = items.selection();
                if selection.is_empty() {
                    return None;
                }
                let files = paths(&selection, cx).into_iter().map(|path| (path, false));
                Some(ExternalDragPayload::Files(FileDragPaths::new(files)))
            })
        })
    }

    fn stack_up(&self, count: usize, cx: &mut App) -> Stack {
        let pressed = self.pressed.map(|pressed| pressed.index);
        let selected = self
            .seen
            .iter()
            .filter(|seen_item| self.selection().contains(seen_item.index));
        let mut seen: Vec<&Seen> = selected.collect();
        seen.sort_by_key(|seen_item| Some(seen_item.index) != pressed);
        let cards = seen
            .into_iter()
            .take(CARDS_IN_STACK)
            .map(|seen_item| DraggedCard {
                photo: seen_item.photo,
                color: self.source.tile(seen_item.index).color,
                picture: self.picture(seen_item.index),
            })
            .collect();
        Stack {
            cards,
            total: format!("{count} items").into(),
            since: (count > 1 && !still(cx)).then(|| now(cx)),
        }
    }
}

fn remember_press_point(area: Stateful<Div>) -> Stateful<Div> {
    area.on_aux_click(|_, _, _| {})
}

pub(super) fn listen_for_marquee(mosaic: &Entity<Mosaic>, window: &mut Window, cx: &App) {
    if mosaic.read(cx).marquee.is_none() {
        return;
    }
    let mosaic = mosaic.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
            mosaic.update(cx, |mosaic, cx| mosaic.drag_marquee(event.position, cx));
        }
    });
}
