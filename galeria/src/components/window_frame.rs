use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use rookery_ui::{
    Breakpoint, ColumnState, EmptyState, GroupTitle, Host, Icon, IconButton, NavItem, Overlay,
    Plate, PropertyRow, SearchBox, State, WindowFrame,
};

pub(crate) struct Exemplo {
    busca: Entity<SearchBox>,
    por_cima: Overlay,
    lateral: ColumnState,
    detalhes: ColumnState,
}

impl Exemplo {
    pub fn novo(cx: &mut Context<Self>) -> Self {
        Self {
            busca: cx.new(|cx| SearchBox::new("Buscar", cx)),
            por_cima: Overlay::Nothing,
            lateral: ColumnState::Open,
            detalhes: ColumnState::Open,
        }
    }

    fn mostra_a_placa(&self, quebra: Breakpoint) -> bool {
        match quebra {
            Breakpoint::Compact => true,
            Breakpoint::Narrow => self.por_cima == Overlay::Sidebar,
            Breakpoint::Medium | Breakpoint::Wide => self.lateral == ColumnState::Open,
        }
    }

    fn mostrar(&mut self, coluna: Overlay, cx: &mut Context<Self>) {
        self.por_cima = if self.por_cima == coluna {
            Overlay::Nothing
        } else {
            coluna
        };
        cx.notify();
    }
}

impl Render for Exemplo {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let exemplo = cx.entity();
        let quebra = Breakpoint::from_width(janela.viewport_size().width);
        let mut placa = Plate::new("galeria")
            .action(IconButton::new("nova", Icon::Plus, "Novo").on(Host::Plate));
        let botao_da_barra = IconButton::new("barra", Icon::Sidebar, "Barra lateral").on_click(
            cx.listener(move |exemplo, _, _, cx| {
                if quebra < Breakpoint::Medium {
                    exemplo.mostrar(Overlay::Sidebar, cx);
                } else {
                    exemplo.lateral = exemplo.lateral.toggled();
                    cx.notify();
                }
            }),
        );
        let mut nas_ferramentas = None;
        if self.mostra_a_placa(quebra) {
            placa = placa.in_corner(botao_da_barra.on(Host::Plate));
        } else {
            nas_ferramentas = Some(botao_da_barra);
        }
        let conteudo = div()
            .size_full()
            .flex()
            .justify_center()
            .child(EmptyState::new(
                Icon::Mosaic,
                "Aqui vai o conteúdo",
                "A moldura muda sozinha com a largura da janela.",
            ));
        let mut moldura = WindowFrame::new(placa, conteudo)
            .overlay(self.por_cima)
            .sidebar_column(self.lateral)
            .inspector_column(self.detalhes)
            .in_sidebar(GroupTitle::new("Biblioteca").on(Host::Chrome))
            .in_sidebar(
                NavItem::new("tudo", Icon::Library, "Tudo")
                    .count("300")
                    .state(State::Active),
            )
            .in_sidebar(NavItem::new("entrada", Icon::Inbox, "Entrada").count("8"))
            .inspector(PropertyRow::new("formato", "Formato", "JPG"))
            .on_collapse(move |_, cx| {
                exemplo.update(cx, |exemplo, cx| exemplo.mostrar(Overlay::Nothing, cx));
            });
        if let Some(botao) = nas_ferramentas {
            moldura = moldura.tool(botao);
        }
        moldura = moldura.tool(self.busca.clone());
        moldura.tool(
            IconButton::new("detalhes", Icon::Info, "Detalhes").on_click(cx.listener(
                move |exemplo, _, _, cx| {
                    if quebra < Breakpoint::Wide {
                        exemplo.mostrar(Overlay::Inspector, cx);
                    } else {
                        exemplo.detalhes = exemplo.detalhes.toggled();
                        cx.notify();
                    }
                },
            )),
        )
    }
}
