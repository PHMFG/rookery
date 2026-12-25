use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render,
    Window, div,
};
use rookery_tokens::text;
use rookery_ui::{
    Button, Dialog, FloatingSurface, Icon, Intent, Label, MenuAnchor, MenuCommand, MenuEntry,
    Notice, Notices, PopupMenu, State, TextField, Tooltip,
};

use super::{group, row};

pub(super) struct Floating {
    menu: Entity<PopupMenu>,
    tooltip: Entity<Tooltip>,
    create: Entity<Dialog>,
    delete: Entity<Dialog>,
    notices: Entity<Notices>,
}

impl Floating {
    pub fn new(notices: Entity<Notices>, cx: &mut Context<Self>) -> Self {
        let name =
            cx.new(|cx| TextField::new("Nome da pasta", cx).placeholder("Nome da pasta", cx));
        let first_focus = name.focus_handle(cx);
        Self {
            menu: cx.new(|cx| PopupMenu::new("Ações", entries(), cx)),
            tooltip: cx.new(|_| Tooltip::new("Buscar").shortcut("⌘F")),
            create: cx.new(|cx| {
                Dialog::new(
                    "Criar uma pasta?",
                    "Ela aparece na barra lateral.",
                    "Criar",
                    cx,
                )
                .content(name, Some(first_focus))
            }),
            delete: cx.new(|cx| {
                Dialog::new(
                    "Apagar 3 itens para sempre?",
                    "Não dá para desfazer.",
                    "Apagar",
                    cx,
                )
                .intent(Intent::Destructive)
            }),
            notices,
        }
    }

    fn dialogs(&self) -> Vec<AnyElement> {
        let open = |id: &'static str, label: &'static str, dialog: &Entity<Dialog>| {
            let opened = dialog.clone();
            div()
                .child(Button::new(id, label).on_click(move |_, window, cx| {
                    opened.update(cx, |dialog, cx| dialog.open(window, cx));
                }))
                .child(dialog.clone())
                .into_any_element()
        };
        vec![
            open("criar", "Com campo", &self.create),
            open("apagar", "Que apaga", &self.delete),
        ]
    }

    fn notice_buttons(&self) -> Vec<AnyElement> {
        let show = |id: &'static str, label: &'static str, notice: Notice| {
            let notices = self.notices.clone();
            Button::new(id, label)
                .on_click(move |_, window, cx| {
                    notices.update(cx, |notices, cx| notices.show(notice.clone(), window, cx));
                })
                .into_any_element()
        };
        vec![
            show(
                "desfazer",
                "Com desfazer",
                Notice::new("3 itens na lixeira.").offer("Desfazer", |_, _| {}),
            ),
            show(
                "andamento",
                "Em andamento",
                Notice::progress("Importando 120 de 300.", 0.4),
            ),
            show(
                "erro",
                "De erro",
                Notice::error("O disco está cheio. Libere espaço e tente de novo."),
            ),
        ]
    }
}

fn entries() -> Vec<MenuEntry> {
    let act = |_: &mut Window, _: &mut App| {};
    vec![
        MenuCommand::new("Abrir")
            .shortcut("↩")
            .on_choose(act)
            .into(),
        MenuCommand::new("Favorito")
            .checked(State::Active)
            .on_choose(act)
            .into(),
        MenuCommand::new("Mover para")
            .icon(Icon::Folder)
            .submenu([
                MenuEntry::Group("Recentes".into()),
                MenuCommand::new("Viagens").on_choose(act).into(),
                MenuCommand::new("Pantanal").on_choose(act).into(),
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
            .on_choose(act)
            .into(),
    ]
}

impl Render for Floating {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = Button::new("menu", "Abrir menu").on_click(PopupMenu::toggler(&self.menu));
        group(vec![
            row(
                "Menu",
                vec![MenuAnchor::new(trigger, &self.menu).into_any_element()],
            ),
            row("Dica", vec![self.tooltip.clone().into_any_element()]),
            row(
                "Superfície flutuante",
                vec![
                    FloatingSurface::new()
                        .child(Label::new("Qualquer conteúdo", text::BODY_MEDIUM))
                        .into_any_element(),
                ],
            ),
            row("Diálogo", self.dialogs()),
            row("Aviso", self.notice_buttons()),
        ])
    }
}
