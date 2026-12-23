use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, tinta};
use crate::dica::Dica;
use crate::editor::{Editor, EventoDoEditor};
use crate::medida;
use crate::peca::{Uso, anel, contorno_interno, cor_do_anel};
use crate::texto::Texto;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoDoCampo {
    Mudou,
    Confirmou,
}

pub struct Campo {
    editor: Entity<Editor>,
    erro: Option<SharedString>,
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
            erro: None,
            uso: Uso::Livre,
            _escuta: escuta,
        }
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
        self.erro = erro;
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
        let cor_do_erro = cx.tema().sinal.erro;
        let foco = self.editor.read(cx).foco().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(espaco::E4))
            .child(
                caixa(&foco, &self.uso, janela, cx)
                    .child(self.editor.clone())
                    .when(self.erro.is_some(), |caixa| {
                        caixa.child(contorno_interno(raio::CONTROLE, cor_do_erro))
                    }),
            )
            .children(self.erro.clone().map(|erro| {
                Texto::novo(erro, texto::ROTULO_PEQUENO)
                    .id("erro")
                    .cor(cor_do_erro)
            }))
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
        .h(px(altura::CONTROLE))
        .rounded(px(raio::CONTROLE));
    match uso {
        Uso::Desativado(motivo) => base
            .bg(tinta(tema.fundo.controle))
            .opacity(medida::DESATIVADO)
            .tooltip(Dica::nova(motivo.clone()).ao_passar()),
        Uso::Livre if foco.is_focused(janela) => base
            .bg(tinta(tema.fundo.painel))
            .child(anel(raio::CONTROLE, cor_do_anel(janela, cx))),
        Uso::Livre => base
            .bg(tinta(tema.fundo.controle))
            .hover(|caixa| caixa.bg(tinta(tema.fundo.controle_hover))),
    }
}
