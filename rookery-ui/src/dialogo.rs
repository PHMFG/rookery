use gpui::prelude::FluentBuilder;
use gpui::{
    AnyView, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use rookery_tokens::{espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::botao::{Botao, Destaque, Tamanho};
use crate::camada::{Camada, Posicao, suspender};
use crate::desdobra::{Desdobra, Folha};
use crate::medida;
use crate::menu::Natureza;
use crate::movimento::compasso::agora;
use crate::movimento::entrada::{Tardio, surgir};
use crate::teclado::{Avancar, Confirmar, Fechar, Voltar};

const MAXIMO_DE_PASSOS: usize = 10_000;
const PARTES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resposta {
    Confirmou,
    Cancelou,
}

struct Aberto {
    antes: Option<FocusHandle>,
    desdobra: Desdobra,
}

pub struct Dialogo {
    pergunta: SharedString,
    frase: SharedString,
    confirmar: SharedString,
    natureza: Natureza,
    conteudo: Option<AnyView>,
    primeiro_campo: Option<FocusHandle>,
    foco: FocusHandle,
    foco_do_confirmar: FocusHandle,
    foco_do_cancelar: FocusHandle,
    aberto: Option<Aberto>,
}

impl EventEmitter<Resposta> for Dialogo {}

impl Focusable for Dialogo {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Dialogo {
    pub fn novo(
        pergunta: impl Into<SharedString>,
        frase: impl Into<SharedString>,
        confirmar: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            pergunta: pergunta.into(),
            frase: frase.into(),
            confirmar: confirmar.into(),
            natureza: Natureza::Comum,
            conteudo: None,
            primeiro_campo: None,
            foco: cx.focus_handle(),
            foco_do_confirmar: cx.focus_handle().tab_stop(true),
            foco_do_cancelar: cx.focus_handle().tab_stop(true),
            aberto: None,
        }
    }

    pub fn natureza(mut self, natureza: Natureza) -> Self {
        self.natureza = natureza;
        self
    }

    pub fn conteudo(
        mut self,
        conteudo: impl Into<AnyView>,
        primeiro_campo: Option<FocusHandle>,
    ) -> Self {
        self.conteudo = Some(conteudo.into());
        self.primeiro_campo = primeiro_campo;
        self
    }

    pub fn aberto(&self) -> bool {
        self.aberto.is_some()
    }

    pub fn abrir(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.aberto.is_none() {
            self.aberto = Some(Aberto {
                antes: janela.focused(cx),
                desdobra: Desdobra::da_mao(janela, cx),
            });
        }
        self.foco_inicial().focus(janela, cx);
        cx.notify();
    }

    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(aberto) = self.aberto.take() else {
            return;
        };
        match aberto.antes {
            Some(antes) => antes.focus(janela, cx),
            None => janela.blur(cx),
        }
        cx.notify();
    }

    fn foco_inicial(&self) -> FocusHandle {
        match (self.natureza, &self.primeiro_campo) {
            (Natureza::Apagar, _) => self.foco_do_cancelar.clone(),
            (Natureza::Comum, Some(campo)) => campo.clone(),
            (Natureza::Comum, None) => self.foco_do_confirmar.clone(),
        }
    }

    fn responder(&mut self, resposta: Resposta, janela: &mut Window, cx: &mut Context<Self>) {
        self.fechar(janela, cx);
        cx.emit(resposta);
    }

    fn confirmar_pelo_teclado(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.natureza == Natureza::Comum {
            self.responder(Resposta::Confirmou, janela, cx);
        }
    }

    fn teclar(&mut self, evento: &KeyDownEvent, janela: &mut Window, cx: &mut Context<Self>) {
        if evento.keystroke.key == "enter" && self.foco.is_focused(janela) {
            self.confirmar_pelo_teclado(janela, cx);
            cx.stop_propagation();
        }
    }

    fn girar(&self, passo: fn(&mut Window, &mut App), janela: &mut Window, cx: &mut Context<Self>) {
        for _ in 0..MAXIMO_DE_PASSOS {
            passo(janela, cx);
            let dentro = janela
                .focused(cx)
                .is_some_and(|focado| focado != self.foco && self.foco.contains(&focado, janela));
            if dentro {
                return;
            }
        }
        self.foco.focus(janela, cx);
    }

    fn botoes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .justify_end()
            .gap(px(espaco::E8))
            .child(
                Botao::novo("cancelar", "Cancelar")
                    .tamanho(Tamanho::Grande)
                    .foco(&self.foco_do_cancelar)
                    .ao_clicar(cx.listener(|dialogo, _, janela, cx| {
                        dialogo.responder(Resposta::Cancelou, janela, cx);
                    })),
            )
            .child(
                Botao::novo("confirmar", self.confirmar.clone())
                    .tamanho(Tamanho::Grande)
                    .destaque(Destaque::Primario)
                    .foco(&self.foco_do_confirmar)
                    .ao_clicar(cx.listener(|dialogo, _, janela, cx| {
                        dialogo.responder(Resposta::Confirmou, janela, cx);
                    })),
            )
    }

    fn painel(&self, janela: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.tema();
        let desdobra = self
            .aberto
            .as_ref()
            .map_or(Desdobra::pronta(), |aberto| aberto.desdobra);
        desdobra.acompanhar(PARTES, janela, cx);
        let agora = agora(cx);
        let chegou = |parte| desdobra.chegada_da_linha(parte, agora);
        let botoes = Tardio::novo(self.botoes(cx), chegou(2) > 0.0);
        let papel = match self.natureza {
            Natureza::Comum => Role::Dialog,
            Natureza::Apagar => Role::AlertDialog,
        };
        desdobra
            .abrir(Folha::flutuante(raio::PAINEL, cx), cx)
            .id("dialogo")
            .role(papel)
            .aria_label(self.pergunta.clone())
            .aria_description(self.frase.clone())
            .a11y_synthetic_children(|arvore| arvore.parent_node().set_modal())
            .track_focus(&self.foco)
            .flex()
            .flex_col()
            .gap(px(espaco::E16))
            .w(px(medida::DIALOGO))
            .max_w_full()
            .p(px(espaco::E16))
            .child(surgir(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(espaco::E8))
                    .child(
                        com_estilo(div(), texto::TITULO_MEDIO)
                            .text_color(tinta(tema.texto.forte))
                            .child(self.pergunta.clone()),
                    )
                    .child(
                        com_estilo(div(), texto::CORPO_MEDIO)
                            .text_color(tinta(tema.texto.medio))
                            .child(self.frase.clone()),
                    ),
                chegou(0),
            ))
            .children(
                self.conteudo
                    .clone()
                    .map(|conteudo| Tardio::novo(conteudo, chegou(1) > 0.0)),
            )
            .child(botoes)
    }
}

impl Render for Dialogo {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let raiz = div().absolute();
        let veu = cx.tema().fundo.veu;
        raiz.when(self.aberto(), |raiz| {
            let cobertura = div()
                .occlude()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(espaco::E16))
                .bg(tinta(veu))
                .on_any_mouse_down(|_, janela, _| janela.prevent_default())
                .on_action(cx.listener(|dialogo, _: &Avancar, janela, cx| {
                    dialogo.girar(Window::focus_next, janela, cx);
                }))
                .on_action(cx.listener(|dialogo, _: &Voltar, janela, cx| {
                    dialogo.girar(Window::focus_prev, janela, cx);
                }))
                .on_action(cx.listener(|dialogo, _: &Fechar, janela, cx| {
                    dialogo.responder(Resposta::Cancelou, janela, cx);
                }))
                .on_action(cx.listener(|dialogo, _: &Confirmar, janela, cx| {
                    dialogo.confirmar_pelo_teclado(janela, cx);
                }))
                .on_key_down(cx.listener(Self::teclar))
                .child(self.painel(janela, cx));
            raiz.child(suspender(
                cobertura,
                Posicao::JanelaInteira,
                Camada::Dialogo,
            ))
        })
    }
}
