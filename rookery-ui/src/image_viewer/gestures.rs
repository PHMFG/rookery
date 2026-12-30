use gpui::{
    Context, Entity, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PinchEvent, Pixels, Point, ScrollEvent, Window, point,
};
use rookery_tokens::space;

use super::framing::{ACTUAL_SIZE, Zoom, level};
use super::{ImageViewer, ViewerEvent};

use crate::scale::UiScale;
use crate::text_size::{LargerText, SmallerText, StandardText};

const WHEEL_LINE: f32 = 40.0;
const WHEEL_PER_DOUBLING: f32 = 120.0;
const ZOOM_STEP: f32 = 1.25;
const ARROW_STEP: f32 = 2.0 * space::S32;
const LARGE_STEPS: f32 = 4.0;
const SLOP: f32 = space::S4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hand {
    Released,
    Pressed(Point<Pixels>),
    Dragging(Point<Pixels>),
}

fn closer(zoom: f32) -> f32 {
    level(zoom, ZOOM_STEP)
}

fn farther(zoom: f32) -> f32 {
    level(zoom, ZOOM_STEP.recip())
}

impl ImageViewer {
    pub(super) fn scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let step = event
            .delta
            .pixel_delta(UiScale::of(window).draw(WHEEL_LINE));
        if event.modifiers.platform {
            let times = (f32::from(step.y) / WHEEL_PER_DOUBLING).exp2();
            self.multiply_zoom(times, event.position, cx);
        } else {
            self.pan(step, cx);
        }
    }

    pub(super) fn pinch(
        &mut self,
        event: &PinchEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.multiply_zoom(1.0 + event.delta, event.position, cx);
    }

    fn multiply_zoom(&mut self, times: f32, fixed: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(zoom) = self.zoom() {
            self.zoom_at(zoom * times, fixed, cx);
        }
    }

    pub(super) fn zoom_in(&mut self, _: &LargerText, _: &mut Window, cx: &mut Context<Self>) {
        self.change_zoom(closer, cx);
    }

    pub(super) fn zoom_out(&mut self, _: &SmallerText, _: &mut Window, cx: &mut Context<Self>) {
        self.change_zoom(farther, cx);
    }

    pub(super) fn show_actual_size(
        &mut self,
        _: &StandardText,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_zoom(|_| ACTUAL_SIZE, cx);
    }

    fn change_zoom(&mut self, change: impl FnOnce(f32) -> f32, cx: &mut Context<Self>) {
        match self.zoom() {
            Some(zoom) => self.set_zoom(change(zoom), cx),
            None => cx.propagate(),
        }
    }

    pub(super) fn press_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        if keys.modifiers.control || keys.modifiers.alt {
            return;
        }
        let Some(zoom) = self.zoom() else {
            return;
        };
        match keys.key.as_str() {
            "=" | "+" => self.set_zoom(closer(zoom), cx),
            "-" | "_" => self.set_zoom(farther(zoom), cx),
            "0" => self.set_zoom(ACTUAL_SIZE, cx),
            "9" => self.fit(cx),
            arrow if !keys.modifiers.platform => {
                let stride = UiScale::of(window).draw(ARROW_STEP);
                if !self.move_with_arrow(arrow, stride, keys.modifiers.shift, cx) {
                    return;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn move_with_arrow(
        &mut self,
        arrow: &str,
        stride: Pixels,
        with_shift: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let (overflows_width, overflows_height) = self
            .framing
            .map_or((false, false), |framing| framing.overflows_area());
        let step = if with_shift {
            stride * LARGE_STEPS
        } else {
            stride
        };
        let (moves, step) = match arrow {
            "left" => (overflows_width, point(step, Pixels::ZERO)),
            "right" => (overflows_width, point(-step, Pixels::ZERO)),
            "up" => (overflows_height, point(Pixels::ZERO, step)),
            "down" => (overflows_height, point(Pixels::ZERO, -step)),
            _ => (false, Point::default()),
        };
        if moves {
            self.pan(step, cx);
        }
        moves
    }

    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hand = Hand::Pressed(event.position);
        cx.notify();
    }

    fn pointer_moved(&mut self, event: &MouseMoveEvent, scale: UiScale, cx: &mut Context<Self>) {
        let point = event.position;
        let from = match self.hand {
            Hand::Released => return,
            _ if event.pressed_button != Some(MouseButton::Left) => return self.end_drag(cx),
            Hand::Pressed(from) => {
                let step = point - from;
                if step.x.abs().max(step.y.abs()) < scale.draw(SLOP) {
                    return;
                }
                from
            }
            Hand::Dragging(from) => from,
        };
        self.hand = Hand::Dragging(point);
        self.pan(point - from, cx);
        cx.notify();
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.hand = Hand::Released;
        cx.notify();
    }

    fn release(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let hand = self.hand;
        if hand == Hand::Released {
            return;
        }
        self.end_drag(cx);
        if matches!(hand, Hand::Dragging(_)) {
            return;
        }
        if event.click_count == 2 {
            self.toggle(event.position, cx);
        } else if let Some(point) = self.on_image(event.position) {
            cx.emit(ViewerEvent::Clicked(point));
        }
    }

    fn toggle(&mut self, point: Point<Pixels>, cx: &mut Context<Self>) {
        match self.zoom {
            Zoom::Whole => self.zoom_at(ACTUAL_SIZE, point, cx),
            Zoom::At(_) => self.fit(cx),
        }
    }
}

pub(super) fn listen_for_drag(viewer: &Entity<ImageViewer>, window: &mut Window) {
    let (dragged, released) = (viewer.clone(), viewer.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            let scale = UiScale::of(window);
            dragged.update(cx, |viewer, cx| viewer.pointer_moved(event, scale, cx));
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() && event.button == MouseButton::Left {
            released.update(cx, |viewer, cx| viewer.release(event, cx));
        }
    });
}
