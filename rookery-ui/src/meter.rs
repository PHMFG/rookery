use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{radius, space};

use crate::appearance::{ComTema, tinta};
use crate::control::{Peca, Uso};
use crate::size;

const CELULAS: u8 = 5;
const LADO: f32 = 12.0;

type AoMudar = Rc<dyn Fn(u8, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Medidor {
    id: ElementId,
    nome: SharedString,
    cheias: u8,
    ao_mudar: Option<AoMudar>,
}

impl Medidor {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, cheias: u8) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            cheias: cheias.min(CELULAS),
            ao_mudar: None,
        }
    }

    pub fn ao_mudar(mut self, acao: impl Fn(u8, &mut Window, &mut App) + 'static) -> Self {
        self.ao_mudar = Some(Rc::new(acao));
        self
    }
}

fn pela_tecla(tecla: &str, cheias: u8) -> Option<u8> {
    match tecla {
        "right" | "up" => Some((cheias + 1).min(CELULAS)),
        "left" | "down" => Some(cheias.saturating_sub(1)),
        "home" => Some(0),
        "end" => Some(CELULAS),
        numero => numero.parse().ok().filter(|numero| *numero <= CELULAS),
    }
}

fn pelo_clique(celula: u8, cheias: u8) -> u8 {
    if celula == cheias { 0 } else { celula }
}

impl RenderOnce for Medidor {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let cheias = self.cheias;
        let acao = self.ao_mudar;
        let celulas = (1..=CELULAS).map(|celula| {
            let cor = if celula <= cheias {
                tema.accent_text
            } else {
                tema.background.control_hover
            };
            div()
                .id(("celula", usize::from(celula)))
                .py(px((size::ALVO_MINIMO - LADO) / 2.0))
                .pr(px(space::S2))
                .child(
                    div()
                        .size(px(LADO))
                        .rounded(px(radius::CELL))
                        .bg(tinta(cor)),
                )
                .when_some(acao.clone(), |peca, acao| {
                    peca.on_click(move |_, janela, cx| {
                        acao(pelo_clique(celula, cheias), janela, cx);
                    })
                })
        });
        let celulas: Vec<_> = celulas.collect();
        let base = div().flex().flex_none().children(celulas);
        let valor = format!("{cheias} de {CELULAS}");
        let Some(acao) = acao else {
            return base
                .id(self.id)
                .role(Role::Meter)
                .aria_label(self.nome)
                .aria_value(valor)
                .aria_numeric_value(f64::from(cheias))
                .aria_min_numeric_value(0.0)
                .aria_max_numeric_value(f64::from(CELULAS))
                .into_any_element();
        };
        let (somar, tirar, escrever) = (Rc::clone(&acao), Rc::clone(&acao), Rc::clone(&acao));
        Peca::nova(self.id, Role::Slider, self.nome, radius::CELL)
            .montar(base, &Uso::Livre, janela, cx)
            .aria_value(valor)
            .aria_numeric_value(f64::from(cheias))
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(f64::from(CELULAS))
            .aria_numeric_value_step(1.0)
            .on_a11y_action(AccessibleAction::Increment, move |_, janela, cx| {
                somar((cheias + 1).min(CELULAS), janela, cx);
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, janela, cx| {
                tirar(cheias.saturating_sub(1), janela, cx);
            })
            .on_a11y_action(AccessibleAction::SetValue, move |valor, janela, cx| {
                if let Some(ActionData::NumericValue(valor)) = valor {
                    let novo = valor.round().clamp(0.0, f64::from(CELULAS));
                    escrever(novo as u8, janela, cx);
                }
            })
            .on_key_down(move |evento: &KeyDownEvent, janela, cx| {
                if evento.keystroke.modifiers.modified() {
                    return;
                }
                if let Some(novo) = pela_tecla(&evento.keystroke.key, cheias) {
                    if novo != cheias {
                        acao(novo, janela, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn setas_e_numeros_mudam_a_nota_sem_passar_das_pontas() {
        assert_eq!(pela_tecla("right", 5), Some(5));
        assert_eq!(pela_tecla("left", 0), Some(0));
        assert_eq!(pela_tecla("3", 1), Some(3));
        assert_eq!(pela_tecla("7", 1), None);
        assert_eq!(
            (pela_tecla("home", 3), pela_tecla("end", 3)),
            (Some(0), Some(5))
        );
    }

    #[test]
    fn clicar_na_ultima_celula_cheia_limpa_a_nota() {
        assert_eq!((pelo_clique(3, 3), pelo_clique(3, 1)), (0, 3));
    }
}
