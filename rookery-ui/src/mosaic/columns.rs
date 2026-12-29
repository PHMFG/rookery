use gpui::{
    AnyElement, App, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, SharedString, Styled, Text, canvas, div,
};
use rookery_tokens::{space, stroke, text};

use super::Mosaic;
use super::arrangement::{NAME_INDENT, ViewMode};
use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::scale::scaled;
use crate::size;

const NAME_HEADER: &str = "Name";
pub(super) const GAP: f32 = space::S16;

#[derive(Clone, Debug, PartialEq)]
pub struct ListColumn {
    name: SharedString,
    width: f32,
    number: bool,
}

impl ListColumn {
    pub fn new(name: impl Into<SharedString>, width: f32) -> Self {
        Self {
            name: name.into(),
            width: width.max(1.0),
            number: false,
        }
    }

    pub fn number(mut self) -> Self {
        self.number = true;
        self
    }

    fn cell(&self, describe: SharedString) -> Div {
        let cell = div()
            .flex_none()
            .w(scaled(self.width))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(Text::new_inaccessible(describe));
        if self.number { cell.text_right() } else { cell }
    }
}

fn how_many_fit(columns: &[ListColumn], width: f32) -> usize {
    let leftover = width - NAME_INDENT - space::S8 - size::LIST_NAME_WIDTH;
    columns
        .iter()
        .scan(0.0, |used, column| {
            *used += GAP + column.width;
            Some(*used)
        })
        .take_while(|used| *used <= leftover)
        .count()
}

impl Mosaic {
    pub fn show_columns(
        &mut self,
        columns: impl IntoIterator<Item = ListColumn>,
        cx: &mut Context<Self>,
    ) {
        let columns: Vec<_> = columns.into_iter().collect();
        if columns != self.columns {
            self.columns = columns;
            cx.notify();
        }
    }

    pub(super) fn in_columns(&self) -> bool {
        self.view == ViewMode::List && !self.columns.is_empty()
    }

    pub(super) fn visible_columns(&self, width: Pixels) -> &[ListColumn] {
        if self.in_columns() {
            &self.columns[..how_many_fit(&self.columns, self.scale.points(width))]
        } else {
            &[]
        }
    }

    pub(super) fn data(&self, index: usize, width: Pixels, with_reader: bool) -> Vec<SharedString> {
        let count = if with_reader && self.in_columns() {
            self.columns.len()
        } else {
            self.visible_columns(width).len()
        };
        (0..count)
            .map(|which| self.source.data(index, which).into())
            .collect()
    }

    pub(super) fn cells(&self, data: &[SharedString], width: Pixels, cx: &App) -> Vec<AnyElement> {
        let color = cx.theme().text.medium;
        self.visible_columns(width)
            .iter()
            .zip(data)
            .map(|(column, value)| {
                column
                    .cell(value.clone())
                    .text_color(to_hsla(color))
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn spoken_data(&self, data: &[SharedString]) -> Option<String> {
        let spoken: Vec<_> = self
            .columns
            .iter()
            .zip(data)
            .filter(|(_, value)| !value.is_empty())
            .map(|(column, value)| format!("{}: {value}", column.name))
            .collect();
        (!spoken.is_empty()).then(|| spoken.join(", "))
    }

    fn headers(&self, width: Pixels, cx: &App) -> Div {
        let theme = cx.theme();
        let headers = self
            .visible_columns(width)
            .iter()
            .map(|column| column.cell(column.name.clone()));
        with_style(div(), text::LABEL_SMALL)
            .flex()
            .flex_none()
            .items_center()
            .gap(scaled(GAP))
            .size_full()
            .pl(scaled(NAME_INDENT))
            .pr(scaled(space::S8))
            .border_b(scaled(stroke::THIN))
            .border_color(to_hsla(theme.border.subtle))
            .text_color(to_hsla(theme.text.weak))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Text::new_inaccessible(NAME_HEADER.into())),
            )
            .children(headers)
    }
}

pub(super) fn header(mosaic: Entity<Mosaic>) -> impl IntoElement {
    let titles = canvas(
        move |area, window, cx| {
            let headers = mosaic.read(cx).headers(area.size.width, cx);
            let mut headers = headers.into_any_element();
            headers.prepaint_as_root(area.origin, area.size.map(Into::into), window, cx);
            headers
        },
        |_, mut headers, window, cx| headers.paint(window, cx),
    )
    .size_full();
    div()
        .flex_none()
        .w_full()
        .h(scaled(size::LIST_HEADER))
        .px(scaled(space::S12))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .child(titles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_enough_width_the_last_columns_go_first() {
        let columns = [
            ListColumn::new("Format", 60.0),
            ListColumn::new("Dimensions", 100.0),
            ListColumn::new("Size", 80.0).number(),
        ];
        let fixed = NAME_INDENT + space::S8 + size::LIST_NAME_WIDTH;
        let all = fixed + 3.0 * GAP + 240.0;
        assert_eq!(how_many_fit(&columns, all), 3);
        assert_eq!(how_many_fit(&columns, all - 1.0), 2);
        assert_eq!(how_many_fit(&columns, fixed + GAP + 60.0), 1);
        assert_eq!(how_many_fit(&columns, fixed), 0);
        assert_eq!(how_many_fit(&columns, 0.0), 0);
    }
}
