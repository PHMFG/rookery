use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileRect {
    pub index: usize,
    pub x: f32,
    pub top: f64,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrowDirection {
    Above,
    Below,
    Left,
    Right,
}

#[derive(Debug, Default)]
struct ColumnState {
    indices: Vec<u32>,
    tops: Vec<f64>,
    end: f64,
}

#[derive(Debug)]
pub struct TileLayout {
    columns: Vec<ColumnState>,
    column_width: f32,
    gap: f32,
    caption: f32,
}

impl TileLayout {
    pub fn compute(
        heights_per_width: impl ExactSizeIterator<Item = f32>,
        width: f32,
        min_column: f32,
        gap: f32,
    ) -> Self {
        Self::with_captions(heights_per_width, width, min_column, gap, 0.0)
    }

    pub(crate) fn as_list(total: usize, width: f32, height: f32) -> Self {
        let width = width.max(1.0);
        Self::compute((0..total).map(|_| height / width), width, width, 0.0)
    }

    pub(crate) fn with_captions(
        heights_per_width: impl ExactSizeIterator<Item = f32>,
        width: f32,
        min_column: f32,
        gap: f32,
        caption: f32,
    ) -> Self {
        let count = ((width + gap) / (min_column + gap)).floor().max(1.0);
        let column_width = ((width + gap) / count - gap).max(1.0);
        let per_column = heights_per_width.len() / count as usize + 1;
        let mut columns: Vec<ColumnState> = (0..count as usize)
            .map(|_| ColumnState {
                indices: Vec::with_capacity(per_column),
                tops: Vec::with_capacity(per_column),
                end: 0.0,
            })
            .collect();
        for (index, ratio) in heights_per_width.enumerate() {
            let height = f64::from((column_width * ratio).round().max(1.0));
            let column = shortest_column(&mut columns);
            column.indices.push(index as u32);
            column.tops.push(column.end);
            column.end += height + f64::from(gap + caption);
        }
        Self {
            columns,
            column_width,
            gap,
            caption,
        }
    }

    pub fn height(&self) -> f64 {
        let end = self
            .columns
            .iter()
            .fold(0.0, |largest: f64, c| largest.max(c.end));
        (end - f64::from(self.gap)).max(0.0)
    }

    pub fn in_range(&self, range: Range<f64>) -> impl Iterator<Item = TileRect> + '_ {
        self.columns
            .iter()
            .enumerate()
            .flat_map(move |(number, column)| self.places(number, column, range.clone()))
    }

    pub(crate) fn rect_of(&self, index: usize) -> Option<TileRect> {
        self.find(index)
            .map(|(number, position)| self.place(number, position))
    }

    pub(crate) fn at_point(&self, x: f32, y: f64) -> Option<TileRect> {
        let step = self.column_width + self.gap;
        let number = (x / step).floor();
        if number < 0.0 || number as usize >= self.columns.len() {
            return None;
        }
        let number = number as usize;
        let place = self.place(number, self.nearest(number, y)?);
        let end = place.top + f64::from(place.height + self.caption);
        (x < place.x + place.width && (place.top..end).contains(&y)).then_some(place)
    }

    pub(crate) fn neighbor(&self, index: usize, direction: ArrowDirection) -> Option<usize> {
        let (number, position) = self.find(index)?;
        let beside = |number: Option<usize>| {
            let number = number.filter(|number| *number < self.columns.len())?;
            let place = self.rect_of(index)?;
            let middle = place.top + f64::from(place.height) / 2.0;
            Some((number, self.nearest(number, middle)?))
        };
        let (number, position) = match direction {
            ArrowDirection::Above => (number, position.checked_sub(1)?),
            ArrowDirection::Below => (number, position + 1),
            ArrowDirection::Left => beside(number.checked_sub(1))?,
            ArrowDirection::Right => beside(Some(number + 1))?,
        };
        let found = self.columns[number].indices.get(position)?;
        Some(*found as usize)
    }

    fn find(&self, index: usize) -> Option<(usize, usize)> {
        let wanted = u32::try_from(index).ok()?;
        self.columns
            .iter()
            .enumerate()
            .find_map(|(number, column)| {
                let position = column.indices.binary_search(&wanted).ok()?;
                Some((number, position))
            })
    }

    fn nearest(&self, number: usize, y: f64) -> Option<usize> {
        let tops = &self.columns[number].tops;
        let next = tops.partition_point(|top| *top <= y);
        (!tops.is_empty()).then(|| next.saturating_sub(1))
    }

    fn place(&self, number: usize, position: usize) -> TileRect {
        let column = &self.columns[number];
        let top = column.tops[position];
        let next = column.tops.get(position + 1).copied().unwrap_or(column.end);
        TileRect {
            index: column.indices[position] as usize,
            x: number as f32 * (self.column_width + self.gap),
            top,
            width: self.column_width,
            height: (next - top) as f32 - self.gap - self.caption,
        }
    }

    fn places<'a>(
        &'a self,
        number: usize,
        column: &'a ColumnState,
        range: Range<f64>,
    ) -> impl Iterator<Item = TileRect> + 'a {
        let first = column
            .tops
            .partition_point(|top| *top <= range.start)
            .saturating_sub(1);
        (first..column.indices.len())
            .take_while(move |position| column.tops[*position] < range.end)
            .map(move |position| self.place(number, position))
            .filter(move |place| place.top + f64::from(place.height + self.caption) > range.start)
    }
}

fn shortest_column(columns: &mut [ColumnState]) -> &mut ColumnState {
    columns
        .iter_mut()
        .min_by(|a, b| a.end.total_cmp(&b.end))
        .expect("there is always at least one column")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squares(count: usize, width: f32) -> TileLayout {
        TileLayout::compute((0..count).map(|_| 1.0), width, 100.0, 10.0)
    }

    #[test]
    fn the_columns_take_up_the_whole_width() {
        let layout = squares(6, 350.0);
        let places: Vec<_> = layout.in_range(0.0..1.0).collect();
        assert_eq!(places.len(), 3);
        assert_eq!(places[2].x + places[2].width, 350.0);
    }

    #[test]
    fn window_narrower_than_the_column_shows_only_one() {
        let layout = squares(2, 40.0);
        let places: Vec<_> = layout.in_range(0.0..1000.0).collect();
        assert_eq!(places.len(), 2);
        assert!(
            places
                .iter()
                .all(|place| place.x == 0.0 && place.width == 40.0)
        );
    }

    #[test]
    fn item_goes_to_the_shortest_column() {
        let ratios = [3.0, 1.0, 1.0];
        let layout = TileLayout::compute(ratios.into_iter(), 210.0, 100.0, 10.0);
        let third = layout
            .in_range(0.0..1000.0)
            .find(|place| place.index == 2)
            .unwrap();
        assert_eq!((third.x, third.top), (110.0, 110.0));
    }

    #[test]
    fn a_range_brings_only_what_shows_in_it() {
        let layout = squares(100, 100.0);
        let indices: Vec<_> = layout
            .in_range(105.0..225.0)
            .map(|place| place.index)
            .collect();
        assert_eq!(indices, [1, 2]);
    }

    #[test]
    fn last_position_of_a_hundred_thousand_items_does_not_lose_precision() {
        let layout = squares(100_000, 100.0);
        assert_eq!(layout.height(), 100_000.0 * 110.0 - 10.0);
        let last = layout
            .in_range(layout.height() - 1.0..layout.height())
            .last()
            .unwrap();
        assert_eq!((last.index, last.height), (99_999, 100.0));
    }

    #[test]
    fn arrows_follow_the_layout_and_not_the_order() {
        let ratios = [3.0, 1.0, 1.0, 1.0];
        let layout = TileLayout::compute(ratios.into_iter(), 210.0, 100.0, 10.0);
        let neighbor = |index, direction| layout.neighbor(index, direction);
        assert_eq!(neighbor(1, ArrowDirection::Below), Some(2));
        assert_eq!(neighbor(1, ArrowDirection::Above), None);
        assert_eq!(neighbor(0, ArrowDirection::Right), Some(2));
        assert_eq!(neighbor(2, ArrowDirection::Left), Some(0));
        assert_eq!(neighbor(2, ArrowDirection::Right), None);
        assert_eq!(neighbor(0, ArrowDirection::Below), None);
    }

    #[test]
    fn point_in_the_gap_hits_nothing() {
        let layout = squares(4, 210.0);
        let at_point = |x, y| layout.at_point(x, y).map(|place| place.index);
        assert_eq!(at_point(50.0, 50.0), Some(0));
        assert_eq!(at_point(105.0, 50.0), None);
        assert_eq!(at_point(50.0, 105.0), None);
        assert_eq!(at_point(150.0, 150.0), Some(3));
        assert_eq!(at_point(-1.0, 50.0), None);
        assert_eq!(at_point(150.0, 900.0), None);
    }

    #[test]
    fn the_caption_opens_space_below_and_is_also_part_of_the_item() {
        let squares = (0..4).map(|_| 1.0);
        let layout = TileLayout::with_captions(squares, 210.0, 100.0, 10.0, 20.0);
        let third = layout.rect_of(2).unwrap();
        assert_eq!((third.top, third.height), (130.0, 100.0));
        assert_eq!(layout.height(), 250.0);
        let in_caption = layout.at_point(50.0, 110.0).map(|place| place.index);
        assert_eq!(in_caption, Some(0));
        assert!(layout.at_point(50.0, 125.0).is_none());
    }

    #[test]
    fn the_list_has_one_row_per_item() {
        let list = TileLayout::as_list(100_000, 713.0, 36.0);
        let tenth = list.rect_of(10).unwrap();
        assert_eq!((tenth.top, tenth.height, tenth.width), (360.0, 36.0, 713.0));
        assert_eq!(list.height(), 3_600_000.0);
    }

    #[test]
    fn an_empty_source_has_no_height() {
        assert_eq!(squares(0, 100.0).height(), 0.0);
    }
}
