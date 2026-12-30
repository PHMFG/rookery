use std::path::PathBuf;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ElementId, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{cell, radius};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::nav_item::OnDrop;
use crate::nest::{Accepts, DEPTH, Edge, Nest, leave, listen_for_files, nest_border};
use crate::scale::scaled;

#[derive(IntoElement)]
pub struct DropArea {
    id: ElementId,
    name: SharedString,
    content: Vec<AnyElement>,
    accepts: Option<Accepts>,
    on_drop: Option<OnDrop>,
}

impl DropArea {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            content: Vec::new(),
            accepts: None,
            on_drop: None,
        }
    }

    pub fn accept(mut self, accepts: impl Fn(&[PathBuf]) -> bool + 'static) -> Self {
        self.accepts = Some(Rc::new(accepts));
        self
    }

    pub fn on_drop(mut self, action: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.on_drop = Some(Box::new(action));
        self
    }
}

impl ParentElement for DropArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for DropArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let nest = Nest::of(part(&self.id, "nest"), window, cx);
        let border = Edge {
            radius: radius::PANEL,
            dashed: Some(theme.border.strong),
            depth: DEPTH,
            color: theme.accent_text,
        };
        let accepts = self.accepts;
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.name)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .p(scaled(DEPTH as f32 * cell::MOTION))
            .child(nest_border(&nest, border, false))
            .children(self.content)
            .when_some(self.on_drop, |area, action| {
                listen_for_files(area, &nest, accepts.clone()).on_drop(
                    move |paths: &ExternalPaths, window, cx| {
                        leave(&nest, cx);
                        let accepted = accepts
                            .as_ref()
                            .is_none_or(|accepts| accepts(paths.paths()));
                        if accepted {
                            action(paths.paths(), window, cx);
                        }
                    },
                )
            })
    }
}
