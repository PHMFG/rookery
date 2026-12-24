use gpui::{App, KeyBinding, Window, actions};

actions!(element, [FocusNext, FocusPrevious, Close, Confirm]);

pub(crate) fn register(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new("escape", Close, None),
    ]);
    cx.on_action(|_: &FocusNext, cx| in_active_window(cx, Window::focus_next));
    cx.on_action(|_: &FocusPrevious, cx| in_active_window(cx, Window::focus_prev));
}

fn in_active_window(cx: &mut App, step: fn(&mut Window, &mut App)) {
    cx.defer(move |cx| {
        if let Some(window) = cx.active_window() {
            let _window_closed = window.update(cx, |_, window, cx| step(window, cx));
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Previous,
    Next,
}

pub(crate) fn neighbor(
    current: Option<usize>,
    direction: Direction,
    total: usize,
    selectable: impl Fn(usize) -> bool,
) -> Option<usize> {
    let steps = 1..=total;
    match direction {
        Direction::Next => {
            let start = current.unwrap_or(total.saturating_sub(1));
            steps
                .map(|step| (start + step) % total)
                .find(|index| selectable(*index))
        }
        Direction::Previous => {
            let start = current.unwrap_or(0);
            steps
                .map(|step| (start + total - step) % total)
                .find(|index| selectable(*index))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_skips_what_cannot_be_chosen_and_wraps_around() {
        let selectable = |index| index != 1;
        assert_eq!(neighbor(None, Direction::Next, 3, selectable), Some(0));
        assert_eq!(neighbor(Some(0), Direction::Next, 3, selectable), Some(2));
        assert_eq!(neighbor(Some(2), Direction::Next, 3, selectable), Some(0));
        assert_eq!(neighbor(None, Direction::Previous, 3, selectable), Some(2));
        assert_eq!(
            neighbor(Some(2), Direction::Previous, 3, selectable),
            Some(0)
        );
    }

    #[test]
    fn list_with_nothing_to_choose_has_no_neighbor() {
        assert_eq!(neighbor(None, Direction::Next, 0, |_| true), None);
        assert_eq!(neighbor(Some(1), Direction::Previous, 3, |_| false), None);
    }
}
