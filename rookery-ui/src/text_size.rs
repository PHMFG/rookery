use gpui::{App, Global, KeyBinding, Subscription, Window, actions};

use crate::scale::rem_size;

actions!(text_size, [LargerText, SmallerText, StandardText]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextSize(u16);

impl TextSize {
    pub const STANDARD: Self = Self(100);
    pub const ALL: [Self; 5] = [Self::STANDARD, Self(125), Self(150), Self(175), Self(200)];

    pub fn from_percent(percent: u16) -> Self {
        Self::ALL
            .into_iter()
            .min_by_key(|size| size.0.abs_diff(percent))
            .unwrap_or(Self::STANDARD)
    }

    pub fn percent(self) -> u16 {
        self.0
    }

    fn larger(self) -> Self {
        Self::ALL
            .into_iter()
            .find(|size| *size > self)
            .unwrap_or(self)
    }

    fn smaller(self) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|size| *size < self)
            .unwrap_or(self)
    }
}

struct Chosen(TextSize);

impl Global for Chosen {}

pub(crate) fn register(cx: &mut App) {
    cx.set_global(Chosen(TextSize::STANDARD));
    cx.bind_keys([
        KeyBinding::new("cmd-=", LargerText, None),
        KeyBinding::new("cmd-+", LargerText, None),
        KeyBinding::new("cmd--", SmallerText, None),
        KeyBinding::new("cmd-0", StandardText, None),
    ]);
    cx.on_action(|_: &LargerText, cx| set_text_size(cx, text_size(cx).larger()));
    cx.on_action(|_: &SmallerText, cx| set_text_size(cx, text_size(cx).smaller()));
    cx.on_action(|_: &StandardText, cx| set_text_size(cx, TextSize::STANDARD));
}

pub fn text_size(cx: &App) -> TextSize {
    cx.global::<Chosen>().0
}

pub fn set_text_size(cx: &mut App, size: TextSize) {
    if size != text_size(cx) {
        cx.set_global(Chosen(size));
        cx.refresh_windows();
    }
}

pub fn on_text_size(cx: &mut App, action: impl Fn(TextSize, &mut App) + 'static) -> Subscription {
    cx.observe_global::<Chosen>(move |cx| action(text_size(cx), cx))
}

pub(crate) fn apply(window: &mut Window, cx: &App) {
    window.set_rem_size(rem_size(text_size(cx).percent()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_go_from_standard_to_twice_and_stop_at_the_ends() {
        let up: Vec<u16> = std::iter::successors(Some(TextSize::STANDARD), |size| {
            Some(size.larger()).filter(|larger| larger != size)
        })
        .map(TextSize::percent)
        .collect();
        assert_eq!(up, [100, 125, 150, 175, 200]);
        assert_eq!(TextSize(200).smaller(), TextSize(175));
        assert_eq!(TextSize::STANDARD.smaller(), TextSize::STANDARD);
    }

    #[test]
    fn a_kept_number_becomes_the_closest_step() {
        for (kept, percent) in [(0, 100), (100, 100), (130, 125), (190, 200), (900, 200)] {
            assert_eq!(TextSize::from_percent(kept).percent(), percent, "{kept}");
        }
    }
}
