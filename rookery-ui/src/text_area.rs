use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Role, SharedString, Styled, Subscription, Window, div, px,
};
use rookery_tokens::{radius, space, text};

use crate::control::Uso;
use crate::editing::Linhas;
use crate::editor::{Editor, EventoDoEditor};
use crate::scroll_bar::BarraDeRolagem;
use crate::text_field::{EventoDoCampo, caixa};
use crate::warning::Alerta;

const LINHAS_NO_COMECO: usize = 3;
const LINHAS_NO_FIM: usize = 12;

pub struct AreaDeTexto {
    editor: Entity<Editor>,
    alerta: Alerta,
    uso: Uso,
    altura: (usize, usize),
    _escuta: Subscription,
}

impl EventEmitter<EventoDoCampo> for AreaDeTexto {}

impl Focusable for AreaDeTexto {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl AreaDeTexto {
    pub fn nova(nome: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let nome = nome.into();
        let editor =
            cx.new(|cx| Editor::com_linhas(nome, Role::MultilineTextInput, Linhas::Varias, cx));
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
            altura: (LINHAS_NO_COMECO, LINHAS_NO_FIM),
            _escuta: escuta,
        }
    }

    pub fn linhas(mut self, minimo: usize, maximo: usize) -> Self {
        self.altura = (minimo.max(1), maximo.max(minimo).max(1));
        self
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

fn altura_de(linhas: usize) -> f32 {
    let estilo = text::BODY_MEDIUM;
    (estilo.size * estilo.line_height).round() * linhas as f32 + 2.0 * space::S4
}

impl Render for AreaDeTexto {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.read(cx);
        let (foco, rolagem) = (editor.foco().clone(), editor.rolagem().clone());
        let (minimo, maximo) = self.altura;
        div()
            .flex()
            .flex_col()
            .gap(px(space::S4))
            .child(
                caixa(&foco, &self.uso, janela, cx)
                    .h_auto()
                    .items_stretch()
                    .min_h(px(altura_de(minimo)))
                    .max_h(px(altura_de(maximo)))
                    .child(self.editor.clone())
                    .child(BarraDeRolagem::da_alca("rolagem", &rolagem))
                    .children(self.alerta.contorno(radius::CONTROL)),
            )
            .children(self.alerta.legenda(janela, cx))
    }
}
