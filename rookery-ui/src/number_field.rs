use std::ops::RangeInclusive;

use gpui::{
    Action, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyBinding, ParentElement, Render, Role, SharedString, Styled,
    Subscription, Window, div,
};

use crate::text_field::{TextField, TextFieldEvent};

const CONTEXT: &str = "CampoNumerico";
const LARGE_STEP: i64 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = campo_numerico, no_json)]
struct Accumulate(i64);

pub(crate) fn register(cx: &mut App) {
    cx.bind_keys(
        [
            ("up", 1),
            ("down", -1),
            ("shift-up", LARGE_STEP),
            ("shift-down", -LARGE_STEP),
        ]
        .map(|(keys, step)| {
            KeyBinding::new(keys, Accumulate(step), Some("CampoNumerico > Editor"))
        }),
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberChanged(pub i64);

pub struct NumberField {
    field: Entity<TextField>,
    limits: RangeInclusive<i64>,
    number: i64,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<NumberChanged> for NumberField {}

impl Focusable for NumberField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl NumberField {
    pub fn new(
        name: impl Into<SharedString>,
        number: i64,
        limits: RangeInclusive<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let number = inside(number, &limits);
        let name = name.into();
        let field = cx.new(|cx| {
            TextField::with_role(name, Role::NumberInput, cx).with_text(&number.to_string(), cx)
        });
        let focus = field.focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&field, |number_field, _, event, cx| match event {
                TextFieldEvent::Changed => {}
                TextFieldEvent::Confirmed => number_field.accept(cx),
            }),
            cx.on_blur(&focus, window, |number_field, _, cx| {
                number_field.accept(cx)
            }),
        ];
        Self {
            field,
            limits,
            number,
            _subscriptions: subscriptions,
        }
    }

    pub fn number(&self) -> i64 {
        self.number
    }

    pub fn set_number(&mut self, number: i64, cx: &mut Context<Self>) {
        self.number = inside(number, &self.limits);
        self.write(cx);
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        let text = self.number.to_string();
        self.field.update(cx, |field, cx| field.set_text(&text, cx));
    }

    fn written(&self, cx: &App) -> Option<i64> {
        self.field.read(cx).text(cx).trim().parse().ok()
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        self.change_to(self.written(cx).unwrap_or(self.number), cx);
    }

    fn add(&mut self, sum: &Accumulate, _window: &mut Window, cx: &mut Context<Self>) {
        let base = self.written(cx).unwrap_or(self.number);
        self.change_to(base.saturating_add(sum.0), cx);
    }

    fn change_to(&mut self, number: i64, cx: &mut Context<Self>) {
        let before = self.number;
        self.set_number(number, cx);
        if self.number != before {
            cx.emit(NumberChanged(self.number));
        }
    }
}

fn inside(number: i64, limits: &RangeInclusive<i64>) -> i64 {
    number.min(*limits.end()).max(*limits.start())
}

impl Render for NumberField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(CONTEXT)
            .w_full()
            .on_action(cx.listener(Self::add))
            .child(self.field.clone())
    }
}
