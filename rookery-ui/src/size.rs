use std::time::Duration;

use gpui::{BoxShadow, Window, px};
use rookery_tokens::{Color, height, space};

use crate::appearance::to_hsla;
use crate::scale::UiScale;

pub(crate) const RING: f32 = 2.0;
pub(crate) const RING_GAP: f32 = 2.0;
pub(crate) const DISABLED_OPACITY: f32 = 0.4;

pub(crate) const MIN_TARGET: f32 = 24.0;
pub(crate) const STRIP_HEIGHT: f32 = 44.0;
pub(crate) const PROPERTY_HEIGHT: f32 = 24.0;
pub(crate) const SETTING_HEIGHT: f32 = 50.0;
pub(crate) const CAPTION_HEIGHT: f32 = 16.0;
pub(crate) const LIST_HEADER: f32 = height::CONTROL;
pub(crate) const LIST_NAME_WIDTH: f32 = 160.0;
pub(crate) const SECOND_LEVEL_INDENT: f32 = 20.0;
pub(crate) const CORNER_INSET: f32 = space::S4;

pub(crate) const FLOATING_MIN: f32 = 180.0;
pub(crate) const FLOATING_MAX: f32 = 320.0;
pub(crate) const SEARCH_BOX_MIN: f32 = 240.0;
pub(crate) const SEARCH_BOX_MAX: f32 = 480.0;
pub(crate) const DIALOG_WIDTH: f32 = 440.0;
pub(crate) const SIDEBAR_WIDTH: f32 = 184.0;
pub(crate) const INSPECTOR: f32 = 240.0;
pub(crate) const PLATE_HEIGHT: f32 = 80.0;
pub(crate) const THUMBNAIL_HEIGHT: f32 = 56.0;
pub(crate) const THUMBNAIL_MIN_WIDTH: f32 = 80.0;
pub(crate) const EMPTY_STATE_ICON: f32 = 40.0;
pub(crate) const SMALL_ICON: f32 = 16.0;

pub(crate) const TOOLTIP_DELAY: Duration = Duration::from_millis(500);
pub(crate) const SEARCH_DELAY: Duration = Duration::from_millis(300);
pub(crate) const COPIED_DURATION: Duration = Duration::from_secs(2);
pub(crate) const UNDO_NOTICE_DURATION: Duration = Duration::from_secs(10);
pub(crate) const SIMPLE_NOTICE_DURATION: Duration = Duration::from_secs(5);

pub(crate) const SMALLEST_WINDOW: f32 = 344.0;

const BLACK: Color = Color::hex(0x000000);

pub(crate) fn is_cramped(window: &Window) -> bool {
    width_of(window) < SMALLEST_WINDOW
}

pub(crate) fn floating_widths(window: &Window) -> (f32, f32) {
    let room = width_of(window) - 2.0 * space::S8;
    (FLOATING_MIN.min(room), FLOATING_MAX.min(room))
}

fn width_of(window: &Window) -> f32 {
    UiScale::of(window).points(window.viewport_size().width)
}

pub(crate) fn float_shadows(scale: UiScale) -> Vec<BoxShadow> {
    vec![
        shadow(2.0, 4.0, 0.0, BLACK.with_opacity(8), scale),
        shadow(16.0, 40.0, -8.0, BLACK.with_opacity(18), scale),
    ]
}

fn shadow(descent: f32, blur: f32, spread_radius: f32, color: Color, scale: UiScale) -> BoxShadow {
    BoxShadow::new(px(0.0), scale.draw(descent), to_hsla(color))
        .blur_radius(scale.draw(blur))
        .spread_radius(scale.draw(spread_radius))
}
