use gpui::{AnyElement, Context, IntoElement, Render, SharedString, Window};
use rookery_ui::{
    Button, ButtonSize, CheckState, Checkbox, Emphasis, Icon, IconButton, Meter, SegmentedControl,
    SettingRow, Slider, State, Switch, SwitchState,
};

use super::{MOTIVO, com_largura, grupo, linha};

pub(super) struct Escolhas {
    vista: usize,
    tamanho: f32,
    nota: u8,
    chave: SwitchState,
    marcacao: CheckState,
    favorito: State,
}

impl Escolhas {
    pub fn novas() -> Self {
        Self {
            vista: 0,
            tamanho: 180.0,
            nota: 3,
            chave: SwitchState::On,
            marcacao: CheckState::Partial,
            favorito: State::Active,
        }
    }

    fn botoes() -> Vec<AnyElement> {
        let destaques = [
            ("primario", "Importar", Emphasis::Primary),
            ("secundario", "Exportar", Emphasis::Secondary),
            ("fantasma", "Cancelar", Emphasis::Ghost),
        ];
        let mut botoes: Vec<AnyElement> = destaques
            .into_iter()
            .map(|(id, rotulo, destaque)| Button::new(id, rotulo).emphasis(destaque))
            .map(IntoElement::into_any_element)
            .collect();
        botoes.push(
            Button::new("grande", "Nova pasta")
                .emphasis(Emphasis::Primary)
                .size(ButtonSize::Large)
                .icon(Icon::Plus)
                .into_any_element(),
        );
        botoes.push(
            Button::new("parado", "Apagar")
                .icon(Icon::Trash)
                .disabled(MOTIVO)
                .into_any_element(),
        );
        botoes
    }

    fn botoes_de_icone(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let favorito = self.favorito;
        vec![
            IconButton::new("ajustes", Icon::Sliders, "Ajustes")
                .shortcut("⌘,")
                .into_any_element(),
            IconButton::new("favorito", Icon::Star, "Favorito")
                .state(favorito)
                .on_click(cx.listener(|escolhas, _, _, cx| {
                    escolhas.favorito = State::from(escolhas.favorito == State::Normal);
                    cx.notify();
                }))
                .into_any_element(),
            IconButton::new("lixeira", Icon::Trash, "Apagar")
                .disabled(MOTIVO)
                .into_any_element(),
        ]
    }

    fn chaves(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Switch::new("interruptor", "Som", self.chave)
                .on_toggle(cx.processor(Self::trocar_chave))
                .into_any_element(),
            Switch::new("outro", "Avisos", self.chave.toggled())
                .on_toggle(cx.processor(|escolhas, nova: SwitchState, janela, cx| {
                    escolhas.trocar_chave(nova.toggled(), janela, cx);
                }))
                .into_any_element(),
            Switch::new("parado", "Rede", SwitchState::Off)
                .disabled(MOTIVO)
                .into_any_element(),
        ]
    }

    fn trocar_chave(&mut self, nova: SwitchState, _janela: &mut Window, cx: &mut Context<Self>) {
        self.chave = nova;
        cx.notify();
    }

    fn marcas(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut marcas: Vec<AnyElement> =
            [CheckState::Empty, CheckState::Partial, CheckState::Checked]
                .into_iter()
                .enumerate()
                .map(|(indice, marcacao)| {
                    let nome = SharedString::from(format!("{marcacao:?}"));
                    Checkbox::new(("marca", indice), nome, marcacao).into_any_element()
                })
                .collect();
        marcas.push(
            Checkbox::new("viva", "Clique para mudar", self.marcacao)
                .on_toggle(cx.processor(|escolhas, nova, _, cx| {
                    escolhas.marcacao = nova;
                    cx.notify();
                }))
                .into_any_element(),
        );
        marcas
    }

    fn deslizante(&self, cx: &mut Context<Self>) -> Slider {
        Slider::new(
            "tamanho",
            "Tamanho das miniaturas",
            self.tamanho,
            120.0..=320.0,
        )
        .step(10.0)
        .describe(|pontos| format!("{pontos:.0} pontos"))
        .on_change(cx.processor(|escolhas, novo, _, cx| {
            escolhas.tamanho = novo;
            cx.notify();
        }))
    }

    fn medidores(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![
            Meter::new("nota", "Nota", self.nota)
                .on_change(cx.processor(|escolhas, nova, _, cx| {
                    escolhas.nota = nova;
                    cx.notify();
                }))
                .into_any_element(),
            Meter::new("semelhanca", "Semelhança", 4).into_any_element(),
        ]
    }

    fn segmentado(&self, cx: &mut Context<Self>) -> AnyElement {
        SegmentedControl::new("vista", "Vista", self.vista)
            .option_with_icon(Icon::Mosaic, "Mosaico")
            .option_with_icon(Icon::Grid, "Grade")
            .option_with_icon(Icon::List, "Lista")
            .on_choose(cx.processor(|escolhas, nova, _, cx| {
                escolhas.vista = nova;
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for Escolhas {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ajuste = SettingRow::new("ajuste", "Som ao importar", self.chave)
            .help("Toca quando termina.")
            .on_toggle(cx.processor(Self::trocar_chave));
        grupo(vec![
            linha("Botão", Self::botoes()),
            linha("Botão de ícone", self.botoes_de_icone(cx)),
            linha("Segmentado", vec![self.segmentado(cx)]),
            linha("Deslizante", vec![com_largura(self.deslizante(cx))]),
            linha("Medidor", self.medidores(cx)),
            linha("Interruptor", self.chaves(cx)),
            linha("Marca de seleção", self.marcas(cx)),
            linha("Linha de ajuste", vec![com_largura(ajuste)]),
        ])
    }
}
