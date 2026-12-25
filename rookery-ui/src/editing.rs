use std::ops::Range;

use crate::grapheme::{from_utf16, next, next_word, previous, previous_word, to_utf16, word_at};

const KEPT_STEPS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    PreviousLetter,
    NextLetter,
    PreviousWord,
    NextWord,
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Extent {
    Move,
    Extend,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Snapshot {
    text: String,
    anchor: usize,
    cursor: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Group {
    #[default]
    Nothing,
    Typing,
    Deleting,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Rows {
    #[default]
    Single,
    Multiple,
}

#[derive(Debug, Default)]
pub(crate) struct Editing {
    rows: Rows,
    current: Snapshot,
    composition: Option<Range<usize>>,
    before: Vec<Snapshot>,
    after: Vec<Snapshot>,
    group: Group,
}

impl Editing {
    pub fn new(text: &str, rows: Rows) -> Self {
        let text = rows.tidy(text);
        let end = text.len();
        Self {
            rows,
            current: Snapshot {
                text,
                anchor: end,
                cursor: end,
            },
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.current.text
    }

    pub fn cursor(&self) -> usize {
        self.current.cursor
    }

    pub fn selection(&self) -> Range<usize> {
        let Snapshot { anchor, cursor, .. } = self.current;
        anchor.min(cursor)..anchor.max(cursor)
    }

    pub fn cursor_at_start(&self) -> bool {
        self.current.cursor < self.current.anchor
    }

    pub fn composition(&self) -> Option<Range<usize>> {
        self.composition.clone()
    }

    pub fn selected(&self) -> &str {
        &self.current.text[self.selection()]
    }

    pub fn move_cursor(&mut self, target: Target, extent: Extent) {
        let selection = self.selection();
        let destination = match (target, extent) {
            (Target::PreviousLetter, Extent::Move) if !selection.is_empty() => selection.start,
            (Target::NextLetter, Extent::Move) if !selection.is_empty() => selection.end,
            _ => self.destination(target),
        };
        self.move_cursor_to(destination, extent);
    }

    pub fn move_cursor_to(&mut self, position: usize, extent: Extent) {
        self.finish_composition();
        self.group = Group::Nothing;
        self.current.cursor = position;
        if extent == Extent::Move {
            self.current.anchor = position;
        }
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.move_cursor_to(range.start, Extent::Move);
        self.move_cursor_to(range.end, Extent::Extend);
    }

    pub fn select_all(&mut self) {
        self.select(0..self.current.text.len());
    }

    pub fn select_word(&mut self, position: usize) {
        self.select(word_at(self.text(), position));
    }

    pub fn write(&mut self, range: Option<Range<usize>>, text: &str) {
        let text = self.rows.tidy(text);
        let is_composing = self.composition.take();
        let continues = self.group == Group::Typing
            && !(text.starts_with(char::is_whitespace) && self.ends_word());
        if is_composing.is_none() && !continues {
            self.remember();
        }
        let range = range.or(is_composing).unwrap_or_else(|| self.selection());
        self.replace(range, &text);
        self.group = Group::Typing;
    }

    pub fn paste(&mut self, text: &str) {
        self.group = Group::Nothing;
        self.write(None, text);
        self.group = Group::Nothing;
    }

    pub fn compose(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        let text = self.rows.tidy(text);
        if self.composition.is_none() && self.group != Group::Typing {
            self.remember();
        }
        let range = range
            .or_else(|| self.composition.clone())
            .unwrap_or_else(|| self.selection());
        let start = range.start;
        self.replace(range, &text);
        self.composition = (!text.is_empty()).then(|| start..start + text.len());
        if let Some(selected) = selected {
            self.current.anchor = start + from_utf16(&text, selected.start);
            self.current.cursor = start + from_utf16(&text, selected.end);
        }
        self.group = Group::Typing;
    }

    pub fn finish_composition(&mut self) {
        self.composition = None;
    }

    pub fn delete(&mut self, target: Target) {
        let selected = self.selection();
        let range = if selected.is_empty() {
            let destination = self.destination(target);
            destination.min(self.current.cursor)..destination.max(self.current.cursor)
        } else {
            selected
        };
        if range.is_empty() {
            return;
        }
        if self.group != Group::Deleting {
            self.remember();
        }
        self.composition = None;
        self.replace(range, "");
        self.group = Group::Deleting;
    }

    pub fn undo(&mut self) -> bool {
        self.step_through_history(|editing| (&mut editing.before, &mut editing.after))
    }

    pub fn redo(&mut self) -> bool {
        self.step_through_history(|editing| (&mut editing.after, &mut editing.before))
    }

    pub fn range_in_utf16(&self, range: &Range<usize>) -> Range<usize> {
        to_utf16(self.text(), range.start)..to_utf16(self.text(), range.end)
    }

    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        from_utf16(self.text(), range.start)..from_utf16(self.text(), range.end)
    }

    fn step_through_history(
        &mut self,
        stacks: impl FnOnce(&mut Self) -> (&mut Vec<Snapshot>, &mut Vec<Snapshot>),
    ) -> bool {
        let current = self.current.clone();
        let (source, destination) = stacks(self);
        let Some(snapshot) = source.pop() else {
            return false;
        };
        destination.push(current);
        self.current = snapshot;
        self.composition = None;
        self.group = Group::Nothing;
        true
    }

    fn remember(&mut self) {
        self.after.clear();
        if self.before.len() == KEPT_STEPS {
            self.before.remove(0);
        }
        self.before.push(self.current.clone());
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.after.clear();
        self.current.cursor = range.start + text.len();
        self.current.anchor = self.current.cursor;
        self.current.text.replace_range(range, text);
    }

    fn ends_word(&self) -> bool {
        self.current.text[..self.current.cursor].ends_with(|letter: char| !letter.is_whitespace())
    }

    fn destination(&self, target: Target) -> usize {
        let (text, cursor) = (self.text(), self.current.cursor);
        match target {
            Target::PreviousLetter => previous(text, cursor),
            Target::NextLetter => next(text, cursor),
            Target::PreviousWord => previous_word(text, cursor),
            Target::NextWord => next_word(text, cursor),
            Target::Start => 0,
            Target::End => text.len(),
        }
    }
}

impl Rows {
    fn tidy(self, text: &str) -> String {
        let clear = |letter: char| match (self, letter) {
            (Self::Multiple, '\n' | '\r') => '\n',
            _ if letter.is_control() => ' ',
            _ => letter,
        };
        text.replace("\r\n", "\n").chars().map(clear).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Editing {
        let mut editing = Editing::default();
        for letter in text.chars() {
            editing.write(None, letter.encode_utf8(&mut [0; 4]));
        }
        editing
    }

    #[test]
    fn undo_removes_one_word_at_a_time() {
        let mut editing = typed("folder of photos");
        assert!(editing.undo());
        assert_eq!(editing.text(), "folder of");
        assert!(editing.undo());
        assert_eq!(editing.text(), "folder");
        assert!(editing.redo());
        assert_eq!(editing.text(), "folder of");
    }

    #[test]
    fn undo_brings_back_the_replaced_selection() {
        let mut editing = Editing::new("one photo", Rows::Single);
        editing.select(0..3);
        editing.write(None, "a");
        assert_eq!(editing.text(), "a photo");
        assert!(editing.undo());
        assert_eq!((editing.text(), editing.selection()), ("one photo", 0..3));
        assert!(!editing.undo());
    }

    #[test]
    fn typing_after_undo_clears_redo() {
        let mut editing = typed("on top");
        editing.undo();
        editing.write(None, "e");
        assert!(!editing.redo());
        assert_eq!(editing.text(), "one");
    }

    #[test]
    fn an_accent_by_composition_replaces_the_mark_with_the_letter() {
        let mut editing = typed("av");
        editing.compose(None, "~", Some(1..1));
        assert_eq!((editing.text(), editing.composition()), ("av~", Some(2..3)));
        editing.write(None, "ã");
        assert_eq!((editing.text(), editing.composition()), ("avã", None));
        assert_eq!(editing.cursor(), "avã".len());
        editing.undo();
        assert_eq!(editing.text(), "");
    }

    #[test]
    fn deleting_removes_the_whole_letter() {
        let mut editing = Editing::new("ona\u{303}", Rows::Single);
        editing.delete(Target::PreviousLetter);
        assert_eq!(editing.text(), "on");
        editing.delete(Target::PreviousWord);
        assert_eq!(editing.text(), "");
        editing.undo();
        assert_eq!(editing.text(), "ona\u{303}");
    }

    #[test]
    fn arrow_without_shift_collapses_the_selection_to_its_end() {
        let mut editing = Editing::new("abcd", Rows::Single);
        editing.select(1..3);
        editing.move_cursor(Target::PreviousLetter, Extent::Move);
        assert_eq!(editing.selection(), 1..1);
        editing.move_cursor(Target::End, Extent::Extend);
        assert_eq!((editing.selection(), editing.selected()), (1..4, "bcd"));
        editing.move_cursor(Target::Start, Extent::Extend);
        assert!(editing.cursor_at_start());
        assert_eq!(editing.selection(), 0..1);
    }

    #[test]
    fn with_multiple_lines_a_pasted_break_stays_a_break() {
        let mut editing = Editing::new("", Rows::Multiple);
        editing.paste("a\r\nb\rc\td");
        assert_eq!(editing.text(), "a\nb\nc d");
        editing.delete(Target::PreviousWord);
        assert_eq!(editing.text(), "a\nb\nc ");
    }

    #[test]
    fn pasted_line_break_becomes_a_space() {
        let mut editing = Editing::default();
        editing.paste("a\r\nb\tc");
        assert_eq!(editing.text(), "a b c");
    }

    #[test]
    fn pasting_is_a_separate_step_from_what_was_typed() {
        let mut editing = typed("a");
        editing.paste("bc");
        editing.write(None, "d");
        editing.undo();
        assert_eq!(editing.text(), "abc");
        editing.undo();
        assert_eq!(editing.text(), "a");
    }
}
