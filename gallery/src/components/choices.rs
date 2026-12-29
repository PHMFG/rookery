use gpui::{AnyElement, Context, IntoElement, Render, SharedString, Window};
use rookery_ui::{
    Button, ButtonSize, CheckState, Checkbox, Emphasis, Icon, IconButton, Meter, NumberedMark,
    SegmentedControl, SettingRow, Slider, State, Switch, SwitchState,
};

use super::{REASON, group, row, with_width};

const MARKS: [usize; 4] = [1, 2, 28, 128];

pub(super) struct Choices {
    view: usize,
    size: f32,
    rating: u8,
    switch_state: SwitchState,
    check_state: CheckState,
    favorite: State,
    open_mark: usize,
}

impl Choices {
    pub fn new() -> Self {
        Self {
            view: 0,
            size: 180.0,
            rating: 3,
            switch_state: SwitchState::On,
            check_state: CheckState::Partial,
            favorite: State::Active,
            open_mark: 2,
        }
    }

    fn buttons() -> Vec<AnyElement> {
        let emphases = [
            ("primary", "Import", Emphasis::Primary),
            ("secondary", "Export", Emphasis::Secondary),
            ("ghost", "Cancel", Emphasis::Ghost),
        ];
        let mut buttons: Vec<AnyElement> = emphases
            .into_iter()
            .map(|(id, label, emphasis)| Button::new(id, label).emphasis(emphasis))
            .map(IntoElement::into_any_element)
            .collect();
        buttons.push(
            Button::new("large", "New folder")
                .emphasis(Emphasis::Primary)
                .size(ButtonSize::Large)
                .icon(Icon::Plus)
                .into_any_element(),
        );
        buttons.push(
            Button::new("disabled", "Delete")
                .icon(Icon::Trash)
                .disabled(REASON)
                .into_any_element(),
        );
        buttons
    }

    fn icon_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let favorite = self.favorite;
        vec![
            IconButton::new("settings", Icon::Sliders, "Settings")
                .shortcut("⌘,")
                .into_any_element(),
            IconButton::new("favorite", Icon::Star, "Favorite")
                .state(favorite)
                .on_click(cx.listener(|choices, _, _, cx| {
                    choices.favorite = State::from(choices.favorite == State::Normal);
                    cx.notify();
                }))
                .into_any_element(),
            IconButton::new("trash", Icon::Trash, "Delete")
                .disabled(REASON)
                .into_any_element(),
        ]
    }

    fn switches(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Switch::new("switch", "Sound", self.switch_state)
                .on_toggle(cx.processor(Self::set_switch))
                .into_any_element(),
            Switch::new("other", "Notices", self.switch_state.toggled())
                .on_toggle(cx.processor(|choices, new: SwitchState, window, cx| {
                    choices.set_switch(new.toggled(), window, cx);
                }))
                .into_any_element(),
            Switch::new("disabled", "Network", SwitchState::Off)
                .disabled(REASON)
                .into_any_element(),
        ]
    }

    fn set_switch(&mut self, new: SwitchState, _window: &mut Window, cx: &mut Context<Self>) {
        self.switch_state = new;
        cx.notify();
    }

    fn checkboxes(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut checkboxes: Vec<AnyElement> =
            [CheckState::Empty, CheckState::Partial, CheckState::Checked]
                .into_iter()
                .enumerate()
                .map(|(index, check_state)| {
                    let name = SharedString::from(format!("{check_state:?}"));
                    Checkbox::new(("checkbox", index), name, check_state).into_any_element()
                })
                .collect();
        checkboxes.push(
            Checkbox::new("live", "Click to change", self.check_state)
                .on_toggle(cx.processor(|choices, new, _, cx| {
                    choices.check_state = new;
                    cx.notify();
                }))
                .into_any_element(),
        );
        checkboxes
    }

    fn slider(&self, cx: &mut Context<Self>) -> Slider {
        Slider::new("size", "Thumbnail size", self.size, 120.0..=320.0)
            .step(10.0)
            .describe(|points| format!("{points:.0} points"))
            .on_change(cx.processor(|choices, new, _, cx| {
                choices.size = new;
                cx.notify();
            }))
    }

    fn meters(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Meter::new("rating", "Rating", self.rating)
                .on_change(cx.processor(|choices, new, _, cx| {
                    choices.rating = new;
                    cx.notify();
                }))
                .into_any_element(),
            Meter::new("similarity", "Similarity", 4).into_any_element(),
        ]
    }

    fn marks(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        MARKS
            .map(|number| {
                NumberedMark::new(("mark", number), number, "Annotation")
                    .state(State::from(self.open_mark == number))
                    .on_click(cx.listener(move |choices, _, _, cx| {
                        choices.open_mark = number;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .into()
    }

    fn segmented_control(&self, cx: &mut Context<Self>) -> AnyElement {
        SegmentedControl::new("view", "View", self.view)
            .option_with_icon(Icon::Mosaic, "Mosaic")
            .option_with_icon(Icon::Grid, "Grid")
            .option_with_icon(Icon::List, "List")
            .on_choose(cx.processor(|choices, new, _, cx| {
                choices.view = new;
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for Choices {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let setting = SettingRow::new("setting", "Sound on import", self.switch_state)
            .help("Plays when it finishes.")
            .on_toggle(cx.processor(Self::set_switch));
        group(vec![
            row("Button", Self::buttons()),
            row("Icon button", self.icon_buttons(cx)),
            row("Segmented control", vec![self.segmented_control(cx)]),
            row("Slider", vec![with_width(self.slider(cx))]),
            row("Meter", self.meters(cx)),
            row("Numbered mark", self.marks(cx)),
            row("Switch", self.switches(cx)),
            row("Checkbox", self.checkboxes(cx)),
            row("Setting row", vec![with_width(setting)]),
        ])
    }
}
