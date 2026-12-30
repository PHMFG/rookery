use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ObjectFit, ParentElement, Pixels, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, div, fill, quad, size, transparent_black,
};
use rookery_macos::VideoFrame;
use rookery_tokens::{Color, Theme, radius};
use rookery_ui::{Icon, ThemeExt, scaled, to_hsla};

use crate::failed::{NOT_PLAYED, failed as cannot_play};
use crate::focus::ring;
use crate::{Player, keys};

type Shade = fn(&Theme) -> Color;
type Placeholder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct VideoView {
    player: Entity<Player>,
    name: SharedString,
    placeholder: Option<Placeholder>,
    background: Shade,
    focus: FocusHandle,
}

impl Focusable for VideoView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl VideoView {
    pub fn new(
        name: impl Into<SharedString>,
        player: Entity<Player>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&player, |_, _, cx| cx.notify()).detach();
        Self {
            player,
            name: name.into(),
            placeholder: None,
            background: |theme| theme.background.panel,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn placeholder<E: IntoElement>(
        mut self,
        placeholder: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.placeholder = Some(Rc::new(move |window, cx| {
            placeholder(window, cx).into_any_element()
        }));
        self
    }

    pub fn with_background(mut self, background: fn(&Theme) -> Color) -> Self {
        self.background = background;
        self
    }
}

impl Render for VideoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let player = self.player.read(cx);
        let failed = player.failure().is_some();
        let state = if player.is_playing() {
            "playing"
        } else {
            "paused"
        };
        let has_frame = player.has_frame();
        let placeholder = self
            .placeholder
            .clone()
            .filter(|_| !has_frame && !failed)
            .map(|placeholder| placeholder(window, cx));
        let background = (self.background)(&cx.theme());
        let (on_click, on_key) = (self.player.clone(), self.player.clone());
        div()
            .id("video")
            .role(Role::Video)
            .aria_label(self.name.clone())
            .aria_value(state)
            .aria_keyshortcuts(keys::SHORTCUTS)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .when(!failed, |element| {
                element
                    .on_click(move |click, _, cx| {
                        if !keys::is_from_space(click) {
                            on_click.update(cx, Player::toggle);
                        }
                    })
                    .on_key_down(move |event, _, cx| {
                        on_key.update(cx, |player, cx| keys::press(player, event, cx));
                    })
            })
            .children(placeholder.map(|shown| div().absolute().inset_0().child(shown)))
            .children(failed.then(|| cannot_play(Icon::Video, "This video can't play", NOT_PLAYED)))
            .child(screen(self.player.clone(), background))
            .children(ring(&self.focus, radius::CONTROL, window, cx))
    }
}

fn screen(player: Entity<Player>, background: Color) -> impl IntoElement {
    canvas(
        move |area, window, cx| {
            let side = longest_side(area, window.scale_factor());
            let (frame, dimensions, moving) = player.update(cx, |player, _| {
                let frame = player.frame(side);
                (frame, player.dimensions(), player.needs_every_frame())
            });
            if moving {
                window.request_animation_frame();
            }
            frame.zip(dimensions)
        },
        move |area, shown, window, _| {
            if let Some((frame, dimensions)) = shown {
                paint(frame, dimensions, area, background, window);
            }
        },
    )
    .absolute()
    .inset_0()
}

fn longest_side(area: Bounds<Pixels>, scale: f32) -> u32 {
    let longest = f32::from(area.size.width.max(area.size.height));
    (longest * scale).ceil().max(1.0) as u32
}

fn paint(
    frame: VideoFrame,
    (width, height): (u32, u32),
    area: Bounds<Pixels>,
    background: Color,
    window: &mut Window,
) {
    let place = ObjectFit::Contain.get_bounds(area, size(width.into(), height.into()));
    let corner = scaled(radius::CONTROL).to_pixels(window.rem_size());
    let background = to_hsla(background);
    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
        window.paint_quad(fill(area, background));
        window.paint_surface(place, frame.into());
        window.paint_quad(quad(
            place.dilate(corner),
            corner * 2.0,
            transparent_black(),
            corner,
            background,
            BorderStyle::Solid,
        ));
    });
}
