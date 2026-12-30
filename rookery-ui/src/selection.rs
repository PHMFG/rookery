use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    ranges: Vec<Range<usize>>,
}

impl Selection {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn only(index: usize) -> Self {
        Self::from_range(index..index + 1)
    }

    pub fn from_range(range: Range<usize>) -> Self {
        Self {
            ranges: if range.is_empty() {
                Vec::new()
            } else {
                vec![range]
            },
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn len(&self) -> usize {
        self.ranges.iter().map(ExactSizeIterator::len).sum()
    }

    pub fn contains(&self, index: usize) -> bool {
        let next = self.ranges.partition_point(|range| range.end <= index);
        self.ranges
            .get(next)
            .is_some_and(|range| range.contains(&index))
    }

    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.ranges.iter().cloned().flatten()
    }

    pub fn ranges(&self) -> &[Range<usize>] {
        &self.ranges
    }

    pub(crate) fn index_without_selected(&self, old: usize) -> Option<usize> {
        let mut before = 0;
        for range in &self.ranges {
            if range.contains(&old) {
                return None;
            }
            if range.start > old {
                break;
            }
            before += range.len();
        }
        Some(old - before)
    }

    pub(crate) fn where_it_was(&self, new: usize) -> usize {
        self.ranges.iter().fold(new, |position, range| {
            if range.start <= position {
                position + range.len()
            } else {
                position
            }
        })
    }

    fn closest_to(&self, index: usize) -> Option<usize> {
        let next = self.ranges.partition_point(|range| range.end <= index);
        let before = next.checked_sub(1).map(|last| self.ranges[last].end - 1);
        let after = self.ranges.get(next).map(|range| range.start.max(index));
        before
            .into_iter()
            .chain(after)
            .min_by_key(|candidate| candidate.abs_diff(index))
    }

    pub fn add_range(&mut self, new: Range<usize>) {
        if new.is_empty() {
            return;
        }
        let first = self.ranges.partition_point(|range| range.end < new.start);
        let after = self.ranges.partition_point(|range| range.start <= new.end);
        let touched = &self.ranges[first..after];
        let start = touched
            .first()
            .map_or(new.start, |range| range.start.min(new.start));
        let end = touched
            .last()
            .map_or(new.end, |range| range.end.max(new.end));
        self.ranges
            .splice(first..after, std::iter::once(start..end));
    }

    pub fn remove(&mut self, index: usize) {
        let found = self.ranges.partition_point(|range| range.end <= index);
        let Some(range) = self.ranges.get(found).cloned() else {
            return;
        };
        if range.contains(&index) {
            let remainders = [range.start..index, index + 1..range.end];
            self.ranges.splice(
                found..=found,
                remainders
                    .into_iter()
                    .filter(|remainder| !remainder.is_empty()),
            );
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Choice {
    selection: Selection,
    before_anchor: Selection,
    anchor: Option<usize>,
    focused: Option<usize>,
}

impl Choice {
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn focused(&self) -> Option<usize> {
        self.focused
    }

    pub fn replace(&mut self, selection: Selection) {
        self.before_anchor = Selection::none();
        self.anchor = None;
        self.focused = self
            .focused
            .filter(|index| selection.contains(*index))
            .or_else(|| selection.indices().next());
        self.selection = selection;
    }

    pub fn only(&mut self, index: usize) {
        self.before_anchor = Selection::none();
        self.set_anchor(index);
        self.selection = Selection::only(index);
    }

    pub fn add(&mut self, index: usize) {
        self.before_anchor = self.selection.clone();
        self.set_anchor(index);
        self.selection.add_range(index..index + 1);
    }

    pub fn remove(&mut self, index: usize) {
        self.selection.remove(index);
        self.before_anchor = self.selection.clone();
        self.set_anchor(self.selection.closest_to(index).unwrap_or(index));
    }

    pub fn extend_to(&mut self, index: usize) {
        let anchor = *self.anchor.get_or_insert(self.focused.unwrap_or(index));
        let range = anchor.min(index)..anchor.max(index) + 1;
        self.selection = self.before_anchor.clone();
        self.selection.add_range(range);
        self.focused = Some(index);
    }

    fn set_anchor(&mut self, index: usize) {
        self.anchor = Some(index);
        self.focused = Some(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(ranges: &[Range<usize>]) -> Selection {
        let mut selection = Selection::none();
        for range in ranges {
            selection.add_range(range.clone());
        }
        selection
    }

    #[test]
    fn touching_ranges_become_one() {
        assert_eq!(with(&[5..6, 0..2, 2..5, 9..10]).ranges(), [0..6, 9..10]);
        assert_eq!(with(&[0..10, 3..4]).ranges(), [Range { start: 0, end: 10 }]);
        assert_eq!(with(&[4..5, 8..9, 0..20]).len(), 20);
    }

    #[test]
    fn removing_from_the_middle_splits_the_range() {
        let mut selection = with(&[Range { start: 0, end: 5 }]);
        selection.remove(2);
        assert_eq!(selection.ranges(), [0..2, 3..5]);
        selection.remove(9);
        selection.remove(0);
        assert_eq!(selection.indices().collect::<Vec<_>>(), [1, 3, 4]);
        assert!(!selection.contains(0) && selection.contains(3) && !selection.contains(5));
    }

    #[test]
    fn shift_replaces_the_range_and_keeps_what_came_before() {
        let mut choice = Choice::default();
        choice.only(2);
        choice.add(10);
        choice.extend_to(13);
        assert_eq!(choice.selection().ranges(), [2..3, 10..14]);
        choice.extend_to(8);
        assert_eq!(choice.selection().ranges(), [2..3, 8..11]);
        assert_eq!(choice.focused(), Some(8));
    }

    #[test]
    fn the_focus_goes_to_the_closest_one_still_selected() {
        for (removed, focused) in [(4, 5), (10, 9), (6, 5), (20, 10), (0, 4)] {
            let mut choice = Choice::default();
            choice.replace(with(&[0..1, 4..7, 9..11, 20..21]));
            choice.remove(removed);
            assert_eq!(choice.focused(), Some(focused), "without {removed}");
        }
        let mut choice = Choice::default();
        choice.only(3);
        choice.remove(3);
        assert_eq!(choice.focused(), Some(3));
        assert!(choice.selection().is_empty());
    }

    #[test]
    fn a_hundred_thousand_selected_items_take_up_one_range() {
        let all = Selection::from_range(0..100_000);
        assert_eq!((all.len(), all.ranges().len()), (100_000, 1));
        assert!(all.contains(99_999));
    }
}
