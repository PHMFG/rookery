use gpui::{
    AnyElement, App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render,
    Window, div,
};
use rookery_tokens::text;
use rookery_ui::{
    Button, Dialog, FloatingSurface, Icon, Intent, Label, MenuAnchor, MenuCommand, MenuEntry,
    Modal, Notice, Notices, PopupMenu, State, TextField, Tooltip,
};

use super::chooser::chooser;
use super::{group, row};

pub(super) struct Floating {
    menu: Entity<PopupMenu>,
    tooltip: Entity<Tooltip>,
    create: Entity<Dialog>,
    delete: Entity<Dialog>,
    choose: Entity<Modal>,
    notices: Entity<Notices>,
}

impl Floating {
    pub fn new(notices: Entity<Notices>, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextField::new("Folder name", cx).placeholder("Folder name", cx));
        let first_focus = name.focus_handle(cx);
        Self {
            menu: cx.new(|cx| PopupMenu::new("Actions", entries(), cx)),
            tooltip: cx.new(|_| Tooltip::new("Search").shortcut("⌘F")),
            create: cx.new(|cx| {
                Dialog::new(
                    "Create a folder?",
                    "It appears in the sidebar.",
                    "Create",
                    cx,
                )
                .content(name, Some(first_focus))
            }),
            delete: cx.new(|cx| {
                Dialog::new(
                    "Delete 3 items permanently?",
                    "You cannot undo this.",
                    "Delete",
                    cx,
                )
                .intent(Intent::Destructive)
            }),
            choose: chooser(cx),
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
            open("create", "With a field", &self.create),
            open("delete", "That deletes", &self.delete),
        ]
    }

    fn modal(&self) -> AnyElement {
        let opened = self.choose.clone();
        div()
            .child(
                Button::new("choose", "Choose images").on_click(move |_, window, cx| {
                    opened.update(cx, |modal, cx| modal.open(window, cx));
                }),
            )
            .child(self.choose.clone())
            .into_any_element()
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
                "undo",
                "With Undo",
                Notice::new("3 items moved to Trash.").offer("Undo", |_, _| {}),
            ),
            show(
                "progress",
                "In progress",
                Notice::progress("Importing 120 of 300.", 0.4),
            ),
            show(
                "error",
                "Error",
                Notice::error("The disk is full. Free up space and try again."),
            ),
        ]
    }
}

fn entries() -> Vec<MenuEntry> {
    let act = |_: &mut Window, _: &mut App| {};
    vec![
        MenuCommand::new("Open").shortcut("↩").on_choose(act).into(),
        MenuCommand::new("Favorite")
            .checked(State::Active)
            .on_choose(act)
            .into(),
        MenuCommand::new("Move to")
            .icon(Icon::Folder)
            .submenu([
                MenuEntry::Group("Recent".into()),
                MenuCommand::new("Trips").on_choose(act).into(),
                MenuCommand::new("Pantanal").on_choose(act).into(),
            ])
            .into(),
        MenuCommand::new("Export")
            .icon(Icon::Export)
            .disabled("The file is still arriving")
            .into(),
        MenuEntry::Divider,
        MenuCommand::new("Delete")
            .icon(Icon::Trash)
            .shortcut("⌫")
            .intent(Intent::Destructive)
            .on_choose(act)
            .into(),
    ]
}

impl Render for Floating {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = Button::new("menu", "Open menu").on_click(PopupMenu::toggler(&self.menu));
        group(vec![
            row(
                "Menu",
                vec![MenuAnchor::new(trigger, &self.menu).into_any_element()],
            ),
            row("Tooltip", vec![self.tooltip.clone().into_any_element()]),
            row(
                "Floating surface",
                vec![
                    FloatingSurface::new()
                        .child(Label::new("Any content", text::BODY_MEDIUM))
                        .into_any_element(),
                ],
            ),
            row("Dialog", self.dialogs()),
            row("Modal", vec![self.modal()]),
            row("Notice", self.notice_buttons()),
        ])
    }
}
