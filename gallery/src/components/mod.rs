mod choices;
pub(crate) mod chooser;
mod content;
mod floating;
mod navigation;
mod window_frame;
pub(crate) mod writing;

use gpui::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{space, text};
use rookery_ui::{Chosen, Label, Notices, ThumbnailRow, scaled};

use crate::motions::photos::Birds;

pub(crate) use window_frame::Example;

use choices::Choices;
use floating::Floating;
use navigation::Navigation;
use writing::Writing;

const NAME_WIDTH: f32 = 136.0;
const COMPONENT_WIDTH: f32 = 240.0;
const PHOTOS: usize = 18;
const REASON: &str = "Select an item first";

#[derive(Clone, Copy)]
pub(crate) enum Subject {
    Choices,
    Writing,
    Navigation,
    Items,
    Waiting,
    Floating,
}

impl Subject {
    pub const ALL: &'static [Self] = &[
        Self::Choices,
        Self::Writing,
        Self::Navigation,
        Self::Items,
        Self::Waiting,
        Self::Floating,
    ];
}

pub(crate) struct Components {
    subjects: &'static [Subject],
    choices: Entity<Choices>,
    writing: Entity<Writing>,
    navigation: Entity<Navigation>,
    floating: Entity<Floating>,
    thumbnails: Entity<ThumbnailRow>,
    notices: Entity<Notices>,
}

impl Components {
    pub fn new(subjects: &'static [Subject], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let notices = cx.new(Notices::new);
        let thumbnails = cx.new(|cx| ThumbnailRow::new(Birds::new(0..PHOTOS), 4, cx));
        cx.subscribe(&thumbnails, |_, thumbnails, Chosen(index), cx| {
            thumbnails.update(cx, |row, cx| row.set_current(*index, cx));
        })
        .detach();
        Self {
            subjects,
            choices: cx.new(|_| Choices::new()),
            writing: cx.new(|cx| Writing::new(window, cx)),
            navigation: cx.new(|_| Navigation::default()),
            floating: cx.new(|cx| Floating::new(notices.clone(), cx)),
            thumbnails,
            notices,
        }
    }

    fn draw(&self, subject: Subject) -> AnyElement {
        match subject {
            Subject::Choices => self.choices.clone().into_any_element(),
            Subject::Writing => self.writing.clone().into_any_element(),
            Subject::Navigation => self.navigation.clone().into_any_element(),
            Subject::Items => content::items(self.thumbnails.clone()).into_any_element(),
            Subject::Waiting => content::waiting_and_empty().into_any_element(),
            Subject::Floating => self.floating.clone().into_any_element(),
        }
    }
}

impl Render for Components {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("components")
                    .size_full()
                    .overflow_y_scroll()
                    .p(scaled(space::S12))
                    .flex()
                    .flex_col()
                    .gap(scaled(space::S16))
                    .children(self.subjects.iter().map(|subject| self.draw(*subject))),
            )
            .child(self.notices.clone())
    }
}

fn group(rows: Vec<AnyElement>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(scaled(space::S16))
        .children(rows)
}

fn row(name: impl Into<SharedString>, examples: Vec<AnyElement>) -> AnyElement {
    let name = name.into();
    div()
        .flex()
        .flex_wrap()
        .gap(scaled(space::S16))
        .child(
            div()
                .flex_none()
                .w(scaled(NAME_WIDTH))
                .child(Label::new(name.clone(), text::LABEL_MEDIUM).id(name)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_basis(scaled(COMPONENT_WIDTH))
                .min_w_0()
                .flex_wrap()
                .items_start()
                .gap(scaled(space::S12))
                .children(examples),
        )
        .into_any_element()
}

fn with_width(component: impl IntoElement) -> AnyElement {
    div()
        .w(scaled(COMPONENT_WIDTH))
        .max_w_full()
        .child(component)
        .into_any_element()
}
