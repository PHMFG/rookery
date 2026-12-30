pub(crate) mod photos;
mod scenes;

use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{radius, space, text};
use rookery_ui::{
    Button, Label, LoadState, Mosaic, Notices, PopupMenu, Preview, SearchBox, TextField, ThemeExt,
    scaled, to_hsla,
};

pub(crate) use scenes::SCENES;

pub(crate) const WIDTH: f32 = 344.0;
pub(crate) const HEIGHT: f32 = 260.0;

type Draw = fn(&mut Demo, &mut Window, &mut Context<Demo>) -> AnyElement;
type Repeat = fn(&mut Demo, &mut Window, &mut Context<Demo>);
type Prepare = fn(&mut Demo, &mut Window, &mut Context<Demo>);

#[derive(Clone, Copy)]
pub(crate) enum Trigger {
    Button(Repeat),
    Hand(&'static str),
}

#[derive(Clone, Copy)]
pub(crate) struct Scene {
    pub name: &'static str,
    pub family: &'static str,
    pub trigger: Trigger,
    pub prepare: Prepare,
    pub draw: Draw,
}

#[derive(Default)]
struct Actors {
    mosaic: Option<Entity<Mosaic>>,
    menu: Option<Entity<PopupMenu>>,
    notices: Option<Entity<Notices>>,
    preview: Option<Entity<Preview>>,
    field: Option<Entity<TextField>>,
    search_box: Option<Entity<SearchBox>>,
}

pub(crate) struct Demo {
    scene: &'static Scene,
    round: usize,
    on: bool,
    load: LoadState,
    volumes: Vec<f32>,
    actors: Actors,
}

impl Demo {
    pub fn new(scene: &'static Scene, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut demo = Self {
            scene,
            round: 0,
            on: false,
            load: LoadState::Ready,
            volumes: Vec::new(),
            actors: Actors::default(),
        };
        (scene.prepare)(&mut demo, window, cx);
        demo
    }

    pub fn repeat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Trigger::Button(repeat) = self.scene.trigger {
            self.round += 1;
            repeat(self, window, cx);
            cx.notify();
        }
    }

    fn after(&self, wait: Duration, cx: &mut Context<Self>, perform: fn(&mut Self)) {
        cx.spawn(async move |demo, cx| {
            cx.background_executor().timer(wait).await;
            let _view_closed = demo.update(cx, |demo, cx| {
                perform(demo);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let scene = self.scene;
        let drawing = (scene.draw)(self, window, cx);
        let footer = match scene.trigger {
            Trigger::Button(_) => Button::new("replay", "Replay")
                .on_click(cx.listener(|demo, _, window, cx| {
                    demo.repeat(window, cx);
                }))
                .into_any_element(),
            Trigger::Hand(instruction) => Label::new(instruction, text::LABEL_SMALL)
                .color(theme.text.medium)
                .into_any_element(),
        };
        div()
            .id(scene.name)
            .flex()
            .flex_col()
            .w(scaled(WIDTH))
            .h(scaled(HEIGHT))
            .gap(scaled(space::S8))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .rounded(scaled(radius::FLOATING))
                    .border(scaled(rookery_tokens::stroke::THIN))
                    .border_color(to_hsla(theme.border.subtle))
                    .child(drawing),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(scaled(rookery_tokens::height::CONTROL))
                    .child(
                        div()
                            .flex()
                            .gap(scaled(space::S8))
                            .child(Label::new(scene.name, text::LABEL_MEDIUM))
                            .child(
                                Label::new(scene.family, text::BODY_MEDIUM)
                                    .id(scene.family)
                                    .color(theme.text.weak),
                            ),
                    )
                    .child(footer),
            )
    }
}

pub(crate) struct Motions {
    demos: Vec<Entity<Demo>>,
}

impl Motions {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        let demos = SCENES
            .iter()
            .map(|scene| cx.new(|cx| Demo::new(scene, window, cx)))
            .collect();
        cx.new(|_| Self { demos })
    }
}

impl Render for Motions {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("motions")
            .size_full()
            .overflow_y_scroll()
            .p(scaled(space::S24))
            .flex()
            .flex_wrap()
            .gap(scaled(space::S24))
            .children(self.demos.iter().cloned())
    }
}
