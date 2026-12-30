use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::{Live, Node};
use gpui::prelude::FluentBuilder;
use gpui::{
    App, Context, Div, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, div,
};
use rookery_tokens::{curve, duration, radius, space, stroke, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::button::{Button, Emphasis};
use crate::icon::Icon;
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::curve::between;
use crate::motion::playback::Slide;
use crate::progress_bar::ProgressBar;
use crate::scale::{UiScale, scaled};
use crate::size;

const TRAVEL: f32 = size::STRIP_HEIGHT + space::S24;

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
struct Offer {
    label: SharedString,
    action: Callback,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tone {
    Normal,
    Error,
    Progress(f32),
}

#[derive(Clone)]
pub struct Notice {
    phrase: SharedString,
    tone: Tone,
    offer: Option<Offer>,
}

impl Notice {
    pub fn new(phrase: impl Into<SharedString>) -> Self {
        Self::with_tone(phrase.into(), Tone::Normal)
    }

    pub fn error(phrase: impl Into<SharedString>) -> Self {
        Self::with_tone(phrase.into(), Tone::Error)
    }

    pub fn progress(phrase: impl Into<SharedString>, fraction: f32) -> Self {
        Self::with_tone(phrase.into(), Tone::Progress(fraction))
    }

    fn with_tone(phrase: SharedString, tone: Tone) -> Self {
        Self {
            phrase,
            tone,
            offer: None,
        }
    }

    pub fn offer(
        mut self,
        label: impl Into<SharedString>,
        action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.offer = Some(Offer {
            label: label.into(),
            action: Rc::new(action),
        });
        self
    }

    fn in_progress(&self) -> bool {
        matches!(self.tone, Tone::Progress(_))
    }

    fn spelled_out(&self) -> SharedString {
        let Some(offer) = &self.offer else {
            return self.phrase.clone();
        };
        let point = if self.phrase.ends_with(['.', '!', '?', '…']) {
            ""
        } else {
            "."
        };
        format!("{}{point} {}", self.phrase, offer.label).into()
    }

    fn describe_node(&self, node: &mut Node) {
        node.set_value(self.spelled_out().as_ref());
        node.set_live(match self.tone {
            Tone::Error => Live::Assertive,
            Tone::Normal | Tone::Progress(_) => Live::Polite,
        });
    }

    fn duration(&self) -> Option<Duration> {
        match (self.tone, &self.offer) {
            (Tone::Progress(_), _) => None,
            (Tone::Normal | Tone::Error, Some(_)) => Some(size::UNDO_NOTICE_DURATION),
            (Tone::Normal | Tone::Error, None) => Some(size::SIMPLE_NOTICE_DURATION),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Announcement {
    Unannounced,
    Spoken,
}

struct Exit {
    notice: Notice,
    slide: Slide,
}

pub struct Notices {
    current: Option<Notice>,
    entrance: Option<Slide>,
    exit: Option<Exit>,
    announcement: Announcement,
    offer_focus: FocusHandle,
    wait: Option<Task<()>>,
}

impl Notices {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            current: None,
            entrance: None,
            exit: None,
            announcement: Announcement::Spoken,
            offer_focus: cx.focus_handle().tab_stop(true),
            wait: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.current.is_some()
    }

    pub fn show(&mut self, notice: Notice, window: &mut Window, cx: &mut Context<Self>) {
        if self.current.is_none() && !still(cx) {
            self.entrance = Some(Slide::new(duration::RESPONSE, now(cx)));
        }
        self.exit = None;
        let continues =
            notice.in_progress() && self.current.as_ref().is_some_and(Notice::in_progress);
        if !continues {
            self.announcement = Announcement::Unannounced;
        }
        self.current = Some(notice);
        self.start_countdown(window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.offer_focus.is_focused(window) {
            window.blur(cx);
        }
        let animates = !still(cx);
        self.exit = self.current.take().filter(|_| animates).map(|notice| Exit {
            notice,
            slide: Slide::new(duration::RESPONSE, now(cx)),
        });
        self.entrance = None;
        self.wait = None;
        cx.notify();
    }

    fn start_countdown(&mut self, window: &Window, cx: &mut Context<Self>) {
        let duration = self.current.as_ref().and_then(Notice::duration);
        self.wait = duration.map(|duration| {
            cx.spawn_in(window, async move |notices, cx| {
                cx.background_executor().timer(duration).await;
                let _window_closed = notices.update_in(cx, Self::time_is_up);
            })
        });
    }

    fn time_is_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.offer_focus.is_focused(window) {
            self.start_countdown(window, cx);
        } else {
            self.close(window, cx);
        }
    }

    fn set_hovered(&mut self, hovered: &bool, window: &mut Window, cx: &mut Context<Self>) {
        if *hovered {
            self.wait = None;
        } else {
            self.start_countdown(window, cx);
        }
    }

    fn accept(&mut self, action: &Callback, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        let action = Rc::clone(action);
        window.defer(cx, move |window, cx| action(window, cx));
    }

    fn descent(&mut self, window: &Window, cx: &App) -> f32 {
        let now = now(cx);
        self.entrance = self.entrance.filter(|entrance| !entrance.finished(now));
        if self
            .exit
            .as_ref()
            .is_some_and(|exit| exit.slide.finished(now))
        {
            self.exit = None;
        }
        match (self.entrance, &self.exit) {
            (Some(entrance), _) => {
                on_next_frame(window);
                between(TRAVEL, 0.0, entrance.progress(curve::SPRING, now))
            }
            (None, Some(exit)) => {
                on_next_frame(window);
                between(0.0, TRAVEL, exit.slide.progress(curve::EASE_IN, now))
            }
            (None, None) => 0.0,
        }
    }

    fn announce(&mut self, window: &Window) -> Announcement {
        let announcement = self.announcement;
        if announcement == Announcement::Unannounced
            && self.current.is_some()
            && window.is_a11y_active()
        {
            self.announcement = Announcement::Spoken;
            on_next_frame(window);
        }
        announcement
    }

    fn card(
        &self,
        notice: &Notice,
        announcement: Announcement,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let role = match notice.tone {
            Tone::Error => Role::Alert,
            Tone::Normal | Tone::Progress(_) => Role::Status,
        };
        let spoken = notice.clone();
        drawing(notice, window, cx)
            .id("notice")
            .role(role)
            .aria_label(notice.phrase.clone())
            .when(announcement == Announcement::Unannounced, |card| {
                card.a11y_synthetic_children(move |tree| spoken.describe_node(tree.parent_node()))
            })
            .occlude()
            .on_hover(cx.listener(Self::set_hovered))
            .children(notice.offer.clone().map(|offer| {
                Button::new("offer", offer.label)
                    .emphasis(Emphasis::Ghost)
                    .focus(&self.offer_focus)
                    .on_click(cx.listener(move |notices, _, window, cx| {
                        notices.accept(&offer.action, window, cx);
                    }))
            }))
    }

    fn leaving_card(notice: &Notice, window: &Window, cx: &App) -> impl IntoElement + use<> {
        drawing(notice, window, cx).id("leaving").children(
            notice
                .offer
                .clone()
                .map(|offer| Button::new("offer", offer.label).emphasis(Emphasis::Ghost)),
        )
    }
}

fn drawing(notice: &Notice, window: &Window, cx: &App) -> Div {
    let theme = cx.theme();
    let cramped = size::is_cramped(window);
    with_style(div(), text::BODY_MEDIUM)
        .flex()
        .items_center()
        .gap(scaled(space::S8))
        .h(scaled(size::STRIP_HEIGHT))
        .max_w_full()
        .pl(scaled(space::S12))
        .pr(scaled(match notice.offer {
            Some(_) => space::S8,
            None => space::S12,
        }))
        .rounded(scaled(radius::FLOATING))
        .bg(to_hsla(theme.background.floating))
        .border(scaled(stroke::THIN))
        .border_color(to_hsla(theme.border.subtle))
        .shadow(size::float_shadows(UiScale::of(window)))
        .text_color(to_hsla(theme.text.strong))
        .when(notice.tone == Tone::Error, |card| {
            card.child(Icon::Alert.draw(theme.signal.error))
        })
        .when(cramped, |card| {
            card.h_auto()
                .min_h(scaled(size::STRIP_HEIGHT))
                .py(scaled(space::S8))
                .flex_wrap()
        })
        .child(
            div()
                .min_w_0()
                .when(!cramped, Styled::truncate)
                .child(notice.phrase.clone()),
        )
        .map(|card| match notice.tone {
            Tone::Progress(fraction) => {
                card.child(div().min_w_0().when(!cramped, Styled::flex_none).child(
                    ProgressBar::new("progress", notice.phrase.clone(), fraction),
                ))
            }
            Tone::Normal | Tone::Error => card,
        })
}

impl Render for Notices {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let descent = self.descent(window, cx);
        let announcement = self.announce(window);
        let card = match (self.current.clone(), &self.exit) {
            (Some(notice), _) => Some(
                self.card(&notice, announcement, window, cx)
                    .into_any_element(),
            ),
            (None, Some(exit)) => {
                Some(Self::leaving_card(&exit.notice, window, cx).into_any_element())
            }
            (None, None) => None,
        };
        div().absolute().inset_0().children(
            card.map(|card| suspend(card, Placement::AtBottom { descent }, Layer::Notice)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_error_interrupts_the_screen_reader() {
        for (notice, urgency) in [
            (Notice::new("Item deleted"), Live::Polite),
            (Notice::progress("Adding", 0.5), Live::Polite),
            (Notice::error("The disk is full"), Live::Assertive),
        ] {
            let mut node = Node::new(Role::Status);
            notice.describe_node(&mut node);
            assert_eq!(node.live(), Some(urgency));
        }
    }

    #[test]
    fn the_offer_comes_after_the_phrase_with_a_single_period() {
        for phrase in ["3 items deleted", "3 items deleted."] {
            let notice = Notice::new(phrase).offer("Undo", |_, _| {});
            assert_eq!(notice.spelled_out(), "3 items deleted. Undo");
        }
    }
}
