use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::{Peca, Uso, parte};
use crate::icon::Icone;
use crate::keyboard::{Sentido, vizinho};
use crate::motion::background::{Fundo, Tons};
use crate::motion::leap::Salto;
use crate::tooltip::Dica;

pub(crate) type AoEscolher = Rc<dyn Fn(usize, &mut Window, &mut App)>;

struct Opcao {
    nome: SharedString,
    icone: Option<Icone>,
}

#[derive(IntoElement)]
pub struct Segmentado {
    id: ElementId,
    nome: SharedString,
    escolhida: usize,
    opcoes: Vec<Opcao>,
    uso: Uso,
    ao_escolher: Option<AoEscolher>,
}

impl Segmentado {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, escolhida: usize) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            escolhida,
            opcoes: Vec::new(),
            uso: Uso::Livre,
            ao_escolher: None,
        }
    }

    pub fn opcao(mut self, nome: impl Into<SharedString>) -> Self {
        self.opcoes.push(Opcao {
            nome: nome.into(),
            icone: None,
        });
        self
    }

    pub fn opcao_com_icone(mut self, icone: Icone, nome: impl Into<SharedString>) -> Self {
        self.opcoes.push(Opcao {
            nome: nome.into(),
            icone: Some(icone),
        });
        self
    }

    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_escolher(mut self, acao: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.ao_escolher = Some(Rc::new(acao));
        self
    }
}

pub(crate) fn com_setas(
    escolhida: usize,
    total: usize,
    ao_escolher: AoEscolher,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |evento, janela, cx| {
        if evento.keystroke.modifiers.modified() {
            return;
        }
        let sentido = match evento.keystroke.key.as_str() {
            "left" | "up" => Sentido::Anterior,
            "right" | "down" => Sentido::Seguinte,
            _ => return,
        };
        if let Some(nova) = vizinho(Some(escolhida), sentido, total, |_| true) {
            ao_escolher(nova, janela, cx);
        }
        cx.stop_propagation();
    }
}

impl RenderOnce for Segmentado {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let acao = self.ao_escolher.filter(|_| self.uso.livre());
        let total = self.opcoes.len();
        let escolhida = self.escolhida;
        let livre = self.uso.livre();
        let salto = Salto::da(parte(&self.id, "salto"), janela, cx);
        let opcoes = self.opcoes.into_iter().enumerate().map(|(indice, opcao)| {
            let ativa = indice == escolhida;
            let cor = if ativa {
                tema.accent_text
            } else {
                tema.text.medium
            };
            let rotulo = match opcao.icone {
                Some(icone) => icone.desenhar(cor).into_any_element(),
                None => com_estilo(div(), text::LABEL_SMALL)
                    .text_color(tinta(if ativa { tema.text.strong } else { cor }))
                    .whitespace_nowrap()
                    .child(opcao.nome.clone())
                    .into_any_element(),
            };
            let respiro = match opcao.icone {
                Some(_) => space::S4,
                None => space::S8,
            };
            div()
                .id(("opcao", indice))
                .role(Role::RadioButton)
                .aria_label(opcao.nome.clone())
                .aria_toggled(if ativa { Toggled::True } else { Toggled::False })
                .aria_position_in_set(indice + 1)
                .aria_size_of_set(total)
                .when(ativa, |peca| peca.aria_active_descendant())
                .flex()
                .flex_none()
                .items_center()
                .h_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(px(height::CONTROL))
                        .h(px(height::CHIP))
                        .px(px(respiro))
                        .relative()
                        .child(salto.medir_opcao(indice))
                        .when(livre && !ativa, |peca| {
                            peca.child(Fundo::novo(
                                ("hover", indice).into(),
                                radius::CELL,
                                Tons {
                                    hover: Some(tema.background.control_hover),
                                    ..Tons::default()
                                },
                            ))
                        })
                        .child(div().relative().child(rotulo)),
                )
                .when(opcao.icone.is_some(), |peca| {
                    peca.tooltip_show_delay(Dica::espera(cx))
                        .tooltip(Dica::nova(opcao.nome).ao_passar())
                })
                .when_some(acao.clone(), |peca, acao| {
                    peca.on_click(move |_, janela, cx| acao(indice, janela, cx))
                })
        });
        let opcoes: Vec<_> = opcoes.collect();
        Peca::nova(self.id, Role::RadioGroup, self.nome, radius::CONTROL)
            .montar(div(), &self.uso, janela, cx)
            .flex()
            .flex_none()
            .h(px(height::CONTROL))
            .px(px(space::S4))
            .rounded(px(radius::CONTROL))
            .bg(tinta(tema.background.control))
            .child(salto.marca(escolhida, radius::CELL, tema.background.panel))
            .children(opcoes)
            .when_some(acao, |peca, acao| {
                peca.on_key_down(com_setas(escolhida, total, acao))
            })
    }
}
