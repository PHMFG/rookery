mod choices;
mod content;
mod floating;
mod navigation;
mod window_frame;
pub(crate) mod writing;

use gpui::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{espaco, texto};
use rookery_ui::{Avisos, Texto};

pub(crate) use window_frame::Exemplo;

use choices::Escolhas;
use floating::Flutuantes;
use navigation::Navegacao;
use writing::Escrita;

const LARGURA_DO_NOME: f32 = 136.0;
const LARGURA_DA_PECA: f32 = 240.0;
const MOTIVO: &str = "Escolha um item antes";

#[derive(Clone, Copy)]
pub(crate) enum Assunto {
    Escolhas,
    Escrita,
    Navegacao,
    Itens,
    Espera,
    Flutuantes,
}

impl Assunto {
    pub const TODOS: &'static [Self] = &[
        Self::Escolhas,
        Self::Escrita,
        Self::Navegacao,
        Self::Itens,
        Self::Espera,
        Self::Flutuantes,
    ];
}

pub(crate) struct Pecas {
    assuntos: &'static [Assunto],
    escolhas: Entity<Escolhas>,
    escrita: Entity<Escrita>,
    navegacao: Entity<Navegacao>,
    flutuantes: Entity<Flutuantes>,
    avisos: Entity<Avisos>,
}

impl Pecas {
    pub fn novas(
        assuntos: &'static [Assunto],
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let avisos = cx.new(Avisos::novos);
        Self {
            assuntos,
            escolhas: cx.new(|_| Escolhas::novas()),
            escrita: cx.new(|cx| Escrita::nova(janela, cx)),
            navegacao: cx.new(|_| Navegacao::default()),
            flutuantes: cx.new(|cx| Flutuantes::novos(avisos.clone(), cx)),
            avisos,
        }
    }

    fn desenhar(&self, assunto: Assunto) -> AnyElement {
        match assunto {
            Assunto::Escolhas => self.escolhas.clone().into_any_element(),
            Assunto::Escrita => self.escrita.clone().into_any_element(),
            Assunto::Navegacao => self.navegacao.clone().into_any_element(),
            Assunto::Itens => content::itens().into_any_element(),
            Assunto::Espera => content::esperas_e_vazio().into_any_element(),
            Assunto::Flutuantes => self.flutuantes.clone().into_any_element(),
        }
    }
}

impl Render for Pecas {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("pecas")
                    .size_full()
                    .overflow_y_scroll()
                    .p(px(espaco::E12))
                    .flex()
                    .flex_col()
                    .gap(px(espaco::E16))
                    .children(self.assuntos.iter().map(|assunto| self.desenhar(*assunto))),
            )
            .child(self.avisos.clone())
    }
}

fn grupo(linhas: Vec<AnyElement>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(espaco::E16))
        .children(linhas)
}

fn linha(nome: impl Into<SharedString>, exemplos: Vec<AnyElement>) -> AnyElement {
    let nome = nome.into();
    div()
        .flex()
        .gap(px(espaco::E16))
        .child(
            div()
                .flex_none()
                .w(px(LARGURA_DO_NOME))
                .child(Texto::novo(nome.clone(), texto::ROTULO_MEDIO).id(nome)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_wrap()
                .items_start()
                .gap(px(espaco::E12))
                .children(exemplos),
        )
        .into_any_element()
}

fn com_largura(peca: impl IntoElement) -> AnyElement {
    div().w(px(LARGURA_DA_PECA)).child(peca).into_any_element()
}
