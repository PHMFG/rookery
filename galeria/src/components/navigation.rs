use gpui::{AnyElement, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use rookery_tokens::{radius, space};
use rookery_ui::{
    Abas, ComTema, Estado, Icone, ItemDeNavegacao, NivelDaBarra, TituloDeGrupo, Trilha, tinta,
};

use super::{com_largura, grupo, linha};

#[derive(Default)]
pub(super) struct Navegacao {
    aba: usize,
    item: usize,
}

const ITENS: [(&str, Icone, &str, NivelDaBarra); 4] = [
    (
        "Biblioteca",
        Icone::Biblioteca,
        "12.480",
        NivelDaBarra::Primeiro,
    ),
    ("Entrada", Icone::Entrada, "8", NivelDaBarra::Primeiro),
    ("Viagens", Icone::Pasta, "312", NivelDaBarra::Primeiro),
    ("Pantanal", Icone::Pasta, "96", NivelDaBarra::Segundo),
];

impl Navegacao {
    fn barra(&self, cx: &mut Context<Self>) -> AnyElement {
        let itens: Vec<ItemDeNavegacao> = ITENS
            .into_iter()
            .enumerate()
            .map(|(indice, (nome, icone, contagem, nivel))| {
                ItemDeNavegacao::novo(("item", indice), icone, nome)
                    .contagem(contagem)
                    .nivel(nivel)
                    .estado(Estado::from(self.item == indice))
                    .ao_clicar(cx.listener(move |navegacao, _, _, cx| {
                        navegacao.item = indice;
                        cx.notify();
                    }))
            })
            .collect();
        let chassi = div()
            .p(px(space::S8))
            .rounded(px(radius::PANEL))
            .bg(tinta(cx.tema().chrome.background))
            .flex()
            .flex_col()
            .gap(px(space::S2))
            .child(TituloDeGrupo::novo("Pastas").onde(rookery_ui::Onde::Chassi))
            .children(itens);
        com_largura(chassi)
    }

    fn abas(&self, cx: &mut Context<Self>) -> AnyElement {
        Abas::novas("abas", "Partes do item", self.aba)
            .aba("Geral")
            .aba("Notas")
            .aba("Histórico")
            .ao_escolher(cx.processor(|navegacao, nova, _, cx| {
                navegacao.aba = nova;
                cx.notify();
            }))
            .into_any_element()
    }
}

fn trilhas() -> Vec<AnyElement> {
    vec![
        Trilha::nova("curta", "Pantanal")
            .anterior("Viagens", |_, _| {})
            .into_any_element(),
        Trilha::nova("longa", "Aves")
            .anterior("Biblioteca", |_, _| {})
            .anterior("Viagens", |_, _| {})
            .anterior("Pantanal", |_, _| {})
            .into_any_element(),
    ]
}

impl Render for Navegacao {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        grupo(vec![
            linha("Item de navegação", vec![self.barra(cx)]),
            linha("Aba", vec![self.abas(cx)]),
            linha("Trilha", trilhas()),
        ])
    }
}
