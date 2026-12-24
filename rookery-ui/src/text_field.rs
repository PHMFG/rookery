use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use rookery_tokens::{height, radius, space};

use crate::appearance::{ComTema, tinta};
use crate::control::{Uso, anel, cor_do_anel};
use crate::editor::{Editor, EventoDoEditor};
use crate::size;
use crate::tooltip::Dica;
use crate::warning::Alerta;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoDoCampo {
    Mudou,
    Confirmou,
}

pub struct Campo {
    editor: Entity<Editor>,
    alerta: Alerta,
    uso: Uso,
    _escuta: Subscription,
}

impl EventEmitter<EventoDoCampo> for Campo {}

impl Focusable for Campo {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl Campo {
    pub fn novo(nome: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self::com_papel(nome.into(), Role::TextInput, cx)
    }

    pub(crate) fn com_papel(nome: SharedString, papel: Role, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::novo(nome, papel, cx));
        let escuta = cx.subscribe(&editor, |_, _, evento, cx| {
            cx.emit(match evento {
                EventoDoEditor::Mudou => EventoDoCampo::Mudou,
                EventoDoEditor::Confirmou => EventoDoCampo::Confirmou,
            });
        });
        Self {
            editor,
            alerta: Alerta::default(),
            uso: Uso::Livre,
            _escuta: escuta,
        }
    }

    pub(crate) fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    pub fn exemplo(self, exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.editor
            .update(cx, |editor, cx| editor.trocar_exemplo(exemplo.into(), cx));
        self
    }

    pub fn com_texto(self, texto: &str, cx: &mut Context<Self>) -> Self {
        self.editor
            .update(cx, |editor, cx| editor.trocar_texto(texto, cx));
        self
    }

    pub fn texto<'a>(&self, cx: &'a App) -> &'a str {
        self.editor.read(cx).texto()
    }

    pub fn trocar_texto(&mut self, texto: &str, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.trocar_texto(texto, cx));
        cx.notify();
    }

    pub fn escolher_tudo(&mut self, janela: &Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.escolher_tudo(janela, cx));
    }

    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>) {
        self.editor.update(cx, |editor, cx| {
            editor.trocar_descricao(erro.clone(), cx);
        });
        self.alerta.trocar(erro, cx);
        cx.notify();
    }

    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.trocar_uso(Uso::Desativado(motivo.into()), cx);
    }

    pub fn ativar(&mut self, cx: &mut Context<Self>) {
        self.trocar_uso(Uso::Livre, cx);
    }

    fn trocar_uso(&mut self, uso: Uso, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.trocar_uso(uso.clone(), cx));
        self.uso = uso;
        cx.notify();
    }
}

impl Render for Campo {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let foco = self.editor.read(cx).foco().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(space::S4))
            .child(
                caixa(&foco, &self.uso, janela, cx)
                    .child(self.editor.clone())
                    .children(self.alerta.contorno(radius::CONTROL)),
            )
            .children(self.alerta.legenda(janela, cx))
    }
}

pub(crate) fn caixa(foco: &FocusHandle, uso: &Uso, janela: &Window, cx: &App) -> Stateful<Div> {
    let tema = cx.tema();
    let base = div()
        .id("caixa")
        .relative()
        .flex()
        .items_center()
        .w_full()
        .h(px(height::CONTROL))
        .rounded(px(radius::CONTROL));
    match uso {
        Uso::Desativado(motivo) => base
            .bg(tinta(tema.background.control))
            .opacity(size::DESATIVADO)
            .tooltip(Dica::nova(motivo.clone()).ao_passar()),
        Uso::Livre if foco.is_focused(janela) => base
            .bg(tinta(tema.background.panel))
            .child(anel(radius::CONTROL, cor_do_anel(janela, cx))),
        Uso::Livre => base
            .bg(tinta(tema.background.control))
            .hover(|caixa| caixa.bg(tinta(tema.background.control_hover))),
    }
}
