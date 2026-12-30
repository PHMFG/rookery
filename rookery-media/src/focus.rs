use gpui::{App, Div, FocusHandle, Styled, Window, div};
use rookery_tokens::{Color, stroke};
use rookery_ui::{ThemeExt, scaled, to_hsla};

const GAP: f32 = 2.0;

pub(crate) fn ring(focus: &FocusHandle, radius: f32, window: &Window, cx: &App) -> Option<Div> {
    let visible = focus.is_focused(window) && window.last_input_was_keyboard();
    let outside = stroke::BRAND + GAP;
    visible.then(|| {
        div()
            .absolute()
            .inset(scaled(-outside))
            .rounded(scaled(radius + outside))
            .border(scaled(stroke::BRAND))
            .border_color(to_hsla(color(window, cx)))
    })
}

fn color(window: &Window, cx: &App) -> Color {
    let theme = cx.theme();
    if window.is_window_active() {
        theme.accent_text
    } else {
        theme.border.strong
    }
}
