use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, Font, Pixels, Point, SharedString, Size, TextAlign, TextRun, Window, WrappedLine,
    point, px, size,
};

struct Paragraph {
    start: usize,
    top: Pixels,
    text: WrappedLine,
}

#[derive(Clone)]
pub(crate) struct Lettering {
    pub font: Font,
    pub size: Pixels,
    pub line_height: Pixels,
}

impl Lettering {
    pub fn current(window: &Window) -> Self {
        let style = window.text_style();
        Self {
            font: style.font(),
            size: style.font_size.to_pixels(window.rem_size()),
            line_height: window.line_height(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct ShapedText {
    paragraphs: Rc<[Paragraph]>,
    line_height: Pixels,
}

impl ShapedText {
    pub fn new(
        text: SharedString,
        runs: &[TextRun],
        width: Option<Pixels>,
        letter: &Lettering,
        window: &Window,
    ) -> Self {
        let line_height = letter.line_height;
        let shaped = window
            .text_system()
            .shape_text(text, letter.size, runs, width, None)
            .unwrap_or_default();
        let (mut start, mut top) = (0, Pixels::ZERO);
        let paragraphs = shaped
            .into_iter()
            .map(|text| {
                let paragraph = Paragraph { start, top, text };
                start += paragraph.text.len() + '\n'.len_utf8();
                top += paragraph.height(line_height);
                paragraph
            })
            .collect();
        Self {
            paragraphs,
            line_height,
        }
    }

    pub fn size(&self) -> Size<Pixels> {
        let width = self
            .paragraphs
            .iter()
            .fold(Pixels::ZERO, |largest, p| largest.max(p.text.width()));
        let height = self.paragraphs.last().map_or(self.line_height, |last| {
            last.top + last.height(self.line_height)
        });
        size(width, height)
    }

    fn at_index(&self, index: usize) -> Option<&Paragraph> {
        let after = self
            .paragraphs
            .partition_point(|paragraph| paragraph.start <= index);
        self.paragraphs.get(after.checked_sub(1)?)
    }

    pub fn position_of(&self, index: usize) -> Point<Pixels> {
        let Some(paragraph) = self.at_index(index) else {
            return Point::default();
        };
        let inside = (index - paragraph.start).min(paragraph.text.len());
        let place = paragraph
            .text
            .position_for_index(inside, self.line_height)
            .unwrap_or_default();
        place + point(Pixels::ZERO, paragraph.top)
    }

    pub fn index_at(&self, target_point: Point<Pixels>) -> usize {
        let y = target_point.y.max(Pixels::ZERO);
        let after = self
            .paragraphs
            .partition_point(|paragraph| paragraph.top <= y);
        let Some(paragraph) = after
            .checked_sub(1)
            .and_then(|index| self.paragraphs.get(index))
        else {
            return 0;
        };
        let last = paragraph.height(self.line_height) - px(1.0);
        let inside = point(target_point.x, (y - paragraph.top).min(last));
        let found = paragraph
            .text
            .closest_index_for_position(inside, self.line_height)
            .unwrap_or_else(|near| near);
        paragraph.start + found
    }

    pub fn on_same_line(&self, index: usize) -> Range<usize> {
        let y = self.position_of(index).y;
        self.index_at(point(Pixels::ZERO, y))..self.index_at(point(Pixels::MAX, y))
    }

    pub fn highlights(&self, selected: &Range<usize>, width: Pixels) -> Vec<Bounds<Pixels>> {
        let (start, end) = (
            self.position_of(selected.start),
            self.position_of(selected.end),
        );
        let height = |top: Pixels, to: Pixels| size(Pixels::ZERO, to - top).height;
        if start.y == end.y {
            return vec![Bounds::new(start, size(end.x - start.x, self.line_height))];
        }
        let second = start.y + self.line_height;
        let mut highlights = vec![Bounds::new(start, size(width - start.x, self.line_height))];
        if end.y > second {
            highlights.push(Bounds::new(
                point(Pixels::ZERO, second),
                size(width, height(second, end.y)),
            ));
        }
        highlights.push(Bounds::new(
            point(Pixels::ZERO, end.y),
            size(end.x, self.line_height),
        ));
        highlights
    }

    pub fn line_height(&self) -> Pixels {
        self.line_height
    }

    pub fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        for paragraph in self.paragraphs.iter() {
            let _glyph_missing = paragraph.text.paint(
                origin + point(Pixels::ZERO, paragraph.top),
                self.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }
}

impl Paragraph {
    fn height(&self, line_height: Pixels) -> Pixels {
        self.text.size(line_height).height
    }
}
