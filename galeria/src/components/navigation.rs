use gpui::{AnyElement, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use rookery_tokens::{radius, space};
use rookery_ui::{
    Breadcrumbs, GroupTitle, Icon, NavItem, SidebarLevel, State, Tabs, ThemeExt, to_hsla,
};

use super::{com_largura, grupo, linha};

#[derive(Default)]
pub(super) struct Navegacao {
    aba: usize,
    item: usize,
}

const ITENS: [(&str, Icon, &str, SidebarLevel); 4] = [
    ("Biblioteca", Icon::Library, "12.480", SidebarLevel::First),
    ("Entrada", Icon::Inbox, "8", SidebarLevel::First),
    ("Viagens", Icon::Folder, "312", SidebarLevel::First),
    ("Pantanal", Icon::Folder, "96", SidebarLevel::Second),
];

impl Navegacao {
    fn barra(&self, cx: &mut Context<Self>) -> AnyElement {
        let itens: Vec<NavItem> = ITENS
            .into_iter()
            .enumerate()
            .map(|(indice, (nome, icone, contagem, nivel))| {
                NavItem::new(("item", indice), icone, nome)
                    .count(contagem)
                    .level(nivel)
                    .state(State::from(self.item == indice))
                    .on_click(cx.listener(move |navegacao, _, _, cx| {
                        navegacao.item = indice;
                        cx.notify();
                    }))
            })
            .collect();
        let chassi = div()
            .p(px(space::S8))
            .rounded(px(radius::PANEL))
            .bg(to_hsla(cx.theme().chrome.background))
            .flex()
            .flex_col()
            .gap(px(space::S2))
            .child(GroupTitle::new("Pastas").on(rookery_ui::Host::Chrome))
            .children(itens);
        com_largura(chassi)
    }

    fn abas(&self, cx: &mut Context<Self>) -> AnyElement {
        Tabs::new("abas", "Partes do item", self.aba)
            .tab("Geral")
            .tab("Notas")
            .tab("Histórico")
            .on_choose(cx.processor(|navegacao, nova, _, cx| {
                navegacao.aba = nova;
                cx.notify();
            }))
            .into_any_element()
    }
}

fn trilhas() -> Vec<AnyElement> {
    vec![
        Breadcrumbs::new("curta", "Pantanal")
            .ancestor("Viagens", |_, _| {})
            .into_any_element(),
        Breadcrumbs::new("longa", "Aves")
            .ancestor("Biblioteca", |_, _| {})
            .ancestor("Viagens", |_, _| {})
            .ancestor("Pantanal", |_, _| {})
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
