use gpui::{AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Styled, Window};

use crate::motion::clock::now;
use crate::motion::entrance::Delayed;
use crate::scale::scaled;
use crate::size;
use crate::unfold::{Unfold, surface};

#[derive(IntoElement, Default)]
pub struct FloatingSurface {
    content: Vec<AnyElement>,
    id: Option<ElementId>,
}

impl FloatingSurface {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn unfold(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl ParentElement for FloatingSurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for FloatingSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let unfold = match self.id {
            Some(id) => *window
                .use_keyed_state(id, cx, |window, cx| Unfold::from_pointer(window, cx))
                .read(cx),
            None => Unfold::ready(),
        };
        unfold.follow(self.content.len(), window, cx);
        let now = now(cx);
        let (narrowest, widest) = size::floating_widths(window);
        surface(unfold, window, cx)
            .min_w(scaled(narrowest))
            .max_w(scaled(widest))
            .children(
                self.content
                    .into_iter()
                    .enumerate()
                    .map(|(index, row)| Delayed::new(row, unfold.row_arrival(index, now) > 0.0)),
            )
    }
}
