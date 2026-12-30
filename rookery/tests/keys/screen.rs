use std::sync::Arc;

use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, KeyBinding, ParentElement,
    Render, Styled, Window, actions, div,
};
use rookery::tokens::space;
use rookery::ui::{Dialog, DialogAnswer, Intent, Mosaic, TextField, TileSource, scaled};

actions!(photos, [DeletePhotos, PastePhoto]);

const CONTENT: &str = "PhotosContent";
const LIST: &str = "PhotosList";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", DeletePhotos, Some(LIST)),
        KeyBinding::new("cmd-v", PastePhoto, Some(CONTENT)),
    ]);
}

pub struct Screen {
    pub title: Entity<TextField>,
    pub mosaic: Entity<Mosaic>,
    pub question: Entity<Dialog>,
    pub deleted: usize,
    pub pasted: usize,
}

impl Screen {
    pub fn new(source: Arc<dyn TileSource>, cx: &mut Context<Self>) -> Self {
        let question = cx.new(|cx| {
            Dialog::new("Delete the photos?", "They go to Trash.", "Delete", cx)
                .intent(Intent::Destructive)
        });
        cx.subscribe(&question, |screen, _, answer, _| {
            screen.deleted += usize::from(*answer == DialogAnswer::Confirmed);
        })
        .detach();
        Self {
            title: cx.new(|cx| TextField::new("Title", cx)),
            mosaic: cx.new(|cx| Mosaic::new(source, cx)),
            question,
            deleted: 0,
            pasted: 0,
        }
    }

    fn delete(&mut self, _: &DeletePhotos, window: &mut Window, cx: &mut Context<Self>) {
        self.question
            .update(cx, |question, cx| question.open(window, cx));
    }

    fn paste(&mut self, _: &PastePhoto, _: &mut Window, _: &mut Context<Self>) {
        self.pasted += 1;
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = div()
            .key_context(LIST)
            .on_action(cx.listener(Self::delete))
            .flex_1()
            .min_h_0()
            .child(self.mosaic.clone());
        let content = div()
            .key_context(CONTENT)
            .on_action(cx.listener(Self::paste))
            .size_full()
            .flex()
            .flex_col()
            .gap(scaled(space::S8))
            .child(self.title.clone())
            .child(list);
        div()
            .relative()
            .size_full()
            .child(content)
            .child(self.question.clone())
    }
}
