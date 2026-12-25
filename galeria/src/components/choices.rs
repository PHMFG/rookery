use gpui::{AnyElement, Context, IntoElement, Render, SharedString, Window};
use rookery_ui::{
    Button, ButtonSize, CheckState, Checkbox, Emphasis, Icon, IconButton, Meter, SegmentedControl,
    SettingRow, Slider, State, Switch, SwitchState,
};

use super::{REASON, group, row, with_width};

pub(super) struct Choices {
    view: usize,
    size: f32,
    rating: u8,
    switch_state: SwitchState,
    check_state: CheckState,
    favorite: State,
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
        }
    }

    fn buttons() -> Vec<AnyElement> {
        let emphases = [
            ("primario", "Importar", Emphasis::Primary),
            ("secundario", "Exportar", Emphasis::Secondary),
            ("fantasma", "Cancelar", Emphasis::Ghost),
        ];
        let mut buttons: Vec<AnyElement> = emphases
            .into_iter()
            .map(|(id, label, emphasis)| Button::new(id, label).emphasis(emphasis))
            .map(IntoElement::into_any_element)
            .collect();
        buttons.push(
            Button::new("grande", "Nova pasta")
                .emphasis(Emphasis::Primary)
                .size(ButtonSize::Large)
                .icon(Icon::Plus)
                .into_any_element(),
        );
        buttons.push(
            Button::new("parado", "Apagar")
                .icon(Icon::Trash)
                .disabled(REASON)
                .into_any_element(),
        );
        buttons
    }

    fn icon_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let favorite = self.favorite;
        vec![
            IconButton::new("ajustes", Icon::Sliders, "Ajustes")
                .shortcut("⌘,")
                .into_any_element(),
            IconButton::new("favorito", Icon::Star, "Favorito")
                .state(favorite)
                .on_click(cx.listener(|choices, _, _, cx| {
                    choices.favorite = State::from(choices.favorite == State::Normal);
                    cx.notify();
                }))
                .into_any_element(),
            IconButton::new("lixeira", Icon::Trash, "Apagar")
                .disabled(REASON)
                .into_any_element(),
        ]
    }

    fn switches(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Switch::new("interruptor", "Som", self.switch_state)
                .on_toggle(cx.processor(Self::set_switch))
                .into_any_element(),
            Switch::new("outro", "Avisos", self.switch_state.toggled())
                .on_toggle(cx.processor(|choices, new: SwitchState, window, cx| {
                    choices.set_switch(new.toggled(), window, cx);
                }))
                .into_any_element(),
            Switch::new("parado", "Rede", SwitchState::Off)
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
                    Checkbox::new(("marca", index), name, check_state).into_any_element()
                })
                .collect();
        checkboxes.push(
            Checkbox::new("viva", "Clique para mudar", self.check_state)
                .on_toggle(cx.processor(|choices, new, _, cx| {
                    choices.check_state = new;
                    cx.notify();
                }))
                .into_any_element(),
        );
        checkboxes
    }

    fn slider(&self, cx: &mut Context<Self>) -> Slider {
        Slider::new(
            "tamanho",
            "Tamanho das miniaturas",
            self.size,
            120.0..=320.0,
        )
        .step(10.0)
        .describe(|points| format!("{points:.0} pontos"))
        .on_change(cx.processor(|choices, new, _, cx| {
            choices.size = new;
            cx.notify();
        }))
    }

    fn meters(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Meter::new("nota", "Nota", self.rating)
                .on_change(cx.processor(|choices, new, _, cx| {
                    choices.rating = new;
                    cx.notify();
                }))
                .into_any_element(),
            Meter::new("semelhanca", "Semelhança", 4).into_any_element(),
        ]
    }

    fn segmented_control(&self, cx: &mut Context<Self>) -> AnyElement {
        SegmentedControl::new("vista", "Vista", self.view)
            .option_with_icon(Icon::Mosaic, "Mosaico")
            .option_with_icon(Icon::Grid, "Grade")
            .option_with_icon(Icon::List, "Lista")
            .on_choose(cx.processor(|choices, new, _, cx| {
                choices.view = new;
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for Choices {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let setting = SettingRow::new("ajuste", "Som ao importar", self.switch_state)
            .help("Toca quando termina.")
            .on_toggle(cx.processor(Self::set_switch));
        group(vec![
            row("Botão", Self::buttons()),
            row("Botão de ícone", self.icon_buttons(cx)),
            row("Segmentado", vec![self.segmented_control(cx)]),
            row("Deslizante", vec![with_width(self.slider(cx))]),
            row("Medidor", self.meters(cx)),
            row("Interruptor", self.switches(cx)),
            row("Marca de seleção", self.checkboxes(cx)),
            row("Linha de ajuste", vec![with_width(setting)]),
        ])
    }
}
