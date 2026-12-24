use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render,
    Window, div,
};
use rookery_tokens::text;
use rookery_ui::{
    Button, Dialog, FloatingSurface, Icon, Intent, Label, MenuAnchor, MenuCommand, MenuEntry,
    Notice, Notices, PopupMenu, State, TextField, Tooltip,
};

use super::{grupo, linha};

pub(super) struct Flutuantes {
    menu: Entity<PopupMenu>,
    dica: Entity<Tooltip>,
    criar: Entity<Dialog>,
    apagar: Entity<Dialog>,
    avisos: Entity<Notices>,
}

impl Flutuantes {
    pub fn novos(avisos: Entity<Notices>, cx: &mut Context<Self>) -> Self {
        let nome =
            cx.new(|cx| TextField::new("Nome da pasta", cx).placeholder("Nome da pasta", cx));
        let primeiro = nome.focus_handle(cx);
        Self {
            menu: cx.new(|cx| PopupMenu::new("Ações", entradas(), cx)),
            dica: cx.new(|_| Tooltip::new("Buscar").shortcut("⌘F")),
            criar: cx.new(|cx| {
                Dialog::new(
                    "Criar uma pasta?",
                    "Ela aparece na barra lateral.",
                    "Criar",
                    cx,
                )
                .content(nome, Some(primeiro))
            }),
            apagar: cx.new(|cx| {
                Dialog::new(
                    "Apagar 3 itens para sempre?",
                    "Não dá para desfazer.",
                    "Apagar",
                    cx,
                )
                .intent(Intent::Destructive)
            }),
            avisos,
        }
    }

    fn dialogos(&self) -> Vec<AnyElement> {
        let abrir = |id: &'static str, rotulo: &'static str, dialogo: &Entity<Dialog>| {
            let aberto = dialogo.clone();
            div()
                .child(Button::new(id, rotulo).on_click(move |_, janela, cx| {
                    aberto.update(cx, |dialogo, cx| dialogo.open(janela, cx));
                }))
                .child(dialogo.clone())
                .into_any_element()
        };
        vec![
            abrir("criar", "Com campo", &self.criar),
            abrir("apagar", "Que apaga", &self.apagar),
        ]
    }

    fn botoes_de_aviso(&self) -> Vec<AnyElement> {
        let mostrar = |id: &'static str, rotulo: &'static str, aviso: Notice| {
            let avisos = self.avisos.clone();
            Button::new(id, rotulo)
                .on_click(move |_, janela, cx| {
                    avisos.update(cx, |avisos, cx| avisos.show(aviso.clone(), janela, cx));
                })
                .into_any_element()
        };
        vec![
            mostrar(
                "desfazer",
                "Com desfazer",
                Notice::new("3 itens na lixeira.").offer("Desfazer", |_, _| {}),
            ),
            mostrar(
                "andamento",
                "Em andamento",
                Notice::progress("Importando 120 de 300.", 0.4),
            ),
            mostrar(
                "erro",
                "De erro",
                Notice::error("O disco está cheio. Libere espaço e tente de novo."),
            ),
        ]
    }
}

fn entradas() -> Vec<MenuEntry> {
    let agir = |_: &mut Window, _: &mut App| {};
    vec![
        MenuCommand::new("Abrir")
            .shortcut("↩")
            .on_choose(agir)
            .into(),
        MenuCommand::new("Favorito")
            .checked(State::Active)
            .on_choose(agir)
            .into(),
        MenuCommand::new("Mover para")
            .icon(Icon::Folder)
            .submenu([
                MenuEntry::Group("Recentes".into()),
                MenuCommand::new("Viagens").on_choose(agir).into(),
                MenuCommand::new("Pantanal").on_choose(agir).into(),
            ])
            .into(),
        MenuCommand::new("Exportar")
            .icon(Icon::Export)
            .disabled("O arquivo ainda está chegando")
            .into(),
        MenuEntry::Divider,
        MenuCommand::new("Apagar")
            .icon(Icon::Trash)
            .shortcut("⌫")
            .intent(Intent::Destructive)
            .on_choose(agir)
            .into(),
    ]
}

impl Render for Flutuantes {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let gatilho = Button::new("menu", "Abrir menu").on_click(PopupMenu::toggler(&self.menu));
        grupo(vec![
            linha(
                "Menu",
                vec![MenuAnchor::new(gatilho, &self.menu).into_any_element()],
            ),
            linha("Dica", vec![self.dica.clone().into_any_element()]),
            linha(
                "Superfície flutuante",
                vec![
                    FloatingSurface::new()
                        .child(Label::new("Qualquer conteúdo", text::BODY_MEDIUM))
                        .into_any_element(),
                ],
            ),
            linha("Diálogo", self.dialogos()),
            linha("Aviso", self.botoes_de_aviso()),
        ])
    }
}
