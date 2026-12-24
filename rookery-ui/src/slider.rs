use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, App, Bounds, ElementId, Entity, Hitbox, HitboxBehavior, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, canvas, div, px, relative,
};
use rookery_tokens::{height, radius};

use crate::appearance::{ComTema, tinta};
use crate::control::{Peca, Uso, parte};
use crate::layer::{Camada, Posicao, suspender};
use crate::tooltip::balao;
use crate::unfold::Desdobra;

const TRILHO: f32 = 4.0;
const CHAVE: f32 = 12.0;
const PASSOS_NA_FAIXA: f32 = 100.0;
const PASSOS_LARGOS: f32 = 10.0;

type AoMudar = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type Dizer = Rc<dyn Fn(f32) -> String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mao {
    #[default]
    Solta,
    Arrastando,
}

#[derive(IntoElement)]
pub struct Deslizante {
    id: ElementId,
    nome: SharedString,
    valor: f32,
    escala: Escala,
    dizer: Dizer,
    uso: Uso,
    ao_mudar: Option<AoMudar>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Escala {
    menor: f32,
    maior: f32,
    passo: f32,
}

impl Escala {
    fn encaixar(self, valor: f32) -> f32 {
        let passos = ((valor - self.menor) / self.passo).round();
        (self.menor + passos * self.passo).clamp(self.menor, self.maior)
    }

    fn fracao(self, valor: f32) -> f32 {
        let largura = self.maior - self.menor;
        if largura > 0.0 {
            ((valor - self.menor) / largura).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn no_ponto(self, x: Pixels, area: Bounds<Pixels>) -> f32 {
        let percurso = f32::from(area.size.width) - CHAVE;
        let fracao = (f32::from(x - area.left()) - CHAVE / 2.0) / percurso.max(1.0);
        self.encaixar(self.menor + fracao.clamp(0.0, 1.0) * (self.maior - self.menor))
    }

    fn pela_tecla(self, evento: &KeyDownEvent, valor: f32) -> Option<f32> {
        let teclas = &evento.keystroke;
        if teclas.modifiers.platform || teclas.modifiers.control || teclas.modifiers.alt {
            return None;
        }
        let passo = if teclas.modifiers.shift {
            self.passo * PASSOS_LARGOS
        } else {
            self.passo
        };
        let novo = match teclas.key.as_str() {
            "right" | "up" => valor + passo,
            "left" | "down" => valor - passo,
            "home" => self.menor,
            "end" => self.maior,
            _ => return None,
        };
        Some(self.encaixar(novo))
    }
}

impl Deslizante {
    pub fn novo(
        id: impl Into<ElementId>,
        nome: impl Into<SharedString>,
        valor: f32,
        faixa: RangeInclusive<f32>,
    ) -> Self {
        let (menor, maior) = (*faixa.start(), faixa.end().max(*faixa.start()));
        Self {
            id: id.into(),
            nome: nome.into(),
            valor: valor.clamp(menor, maior),
            escala: Escala {
                menor,
                maior,
                passo: ((maior - menor) / PASSOS_NA_FAIXA).max(f32::EPSILON),
            },
            dizer: Rc::new(|valor| format!("{valor:.0}")),
            uso: Uso::Livre,
            ao_mudar: None,
        }
    }

    pub fn passo(mut self, passo: f32) -> Self {
        self.escala.passo = passo.max(f32::EPSILON);
        self
    }

    pub fn dizer(mut self, dizer: impl Fn(f32) -> String + 'static) -> Self {
        self.dizer = Rc::new(dizer);
        self
    }

    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_mudar(mut self, acao: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.ao_mudar = Some(Rc::new(acao));
        self
    }
}

fn seguir_a_mao(
    alvo: Hitbox,
    mao: &Entity<Mao>,
    escala: Escala,
    acao: &AoMudar,
    janela: &mut Window,
    cx: &App,
) {
    let area = alvo.bounds;
    let (ao_apertar, segurar) = (Rc::clone(acao), mao.clone());
    janela.on_mouse_event(move |evento: &MouseDownEvent, fase, janela, cx| {
        let no_trilho = evento.button == MouseButton::Left && alvo.is_hovered(janela);
        if fase.bubble() && no_trilho {
            segurar.update(cx, |mao, cx| {
                *mao = Mao::Arrastando;
                cx.notify();
            });
            ao_apertar(escala.no_ponto(evento.position.x, area), janela, cx);
        }
    });
    if *mao.read(cx) == Mao::Solta {
        return;
    }
    let ao_mover = Rc::clone(acao);
    janela.on_mouse_event(move |evento: &MouseMoveEvent, fase, janela, cx| {
        if fase.bubble() && evento.pressed_button == Some(MouseButton::Left) {
            ao_mover(escala.no_ponto(evento.position.x, area), janela, cx);
        }
    });
    let soltar = mao.clone();
    janela.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| {
        if fase.bubble() {
            soltar.update(cx, |mao, cx| {
                *mao = Mao::Solta;
                cx.notify();
            });
        }
    });
}

impl RenderOnce for Deslizante {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let (valor, escala) = (self.valor, self.escala);
        let fracao = escala.fracao(valor);
        let dito = SharedString::from((self.dizer)(valor));
        let mao = janela.use_keyed_state(parte(&self.id, "mao"), cx, |_, _| Mao::default());
        let arrastando = *mao.read(cx) == Mao::Arrastando;
        let acao = self.ao_mudar.filter(|_| self.uso.livre());
        let trilho = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px((height::CONTROL - TRILHO) / 2.0))
            .h(px(TRILHO))
            .rounded(px(radius::CELL))
            .bg(tinta(tema.background.control_hover))
            .child(
                div()
                    .h_full()
                    .w(relative(fracao))
                    .rounded(px(radius::CELL))
                    .bg(tinta(tema.accent_text)),
            );
        let chave = div()
            .absolute()
            .top(px((height::CONTROL - CHAVE) / 2.0))
            .left(relative(fracao))
            .ml(px(-CHAVE * fracao))
            .size(px(CHAVE))
            .rounded(px(radius::CELL))
            .bg(tinta(tema.accent_text))
            .children(arrastando.then(|| {
                let dica = balao(dito.clone(), None, Desdobra::pronta(), cx);
                suspender(dica, Posicao::Abaixo, Camada::Aviso)
            }));
        let da_mao = acao.clone().map(|acao| {
            canvas(
                |area, janela, _| janela.insert_hitbox(area, HitboxBehavior::Normal),
                move |_, alvo, janela, cx| seguir_a_mao(alvo, &mao, escala, &acao, janela, cx),
            )
            .absolute()
            .inset(px(0.0))
        });
        Peca::nova(self.id, Role::Slider, self.nome, radius::CONTROL)
            .montar(div(), &self.uso, janela, cx)
            .aria_value(dito)
            .aria_numeric_value(f64::from(valor))
            .aria_min_numeric_value(f64::from(escala.menor))
            .aria_max_numeric_value(f64::from(escala.maior))
            .aria_numeric_value_step(f64::from(escala.passo))
            .w_full()
            .h(px(height::CONTROL))
            .child(trilho)
            .child(chave)
            .children(da_mao)
            .when_some(acao, |peca, acao| {
                let (somar, tirar, escrever) =
                    (Rc::clone(&acao), Rc::clone(&acao), Rc::clone(&acao));
                peca.on_a11y_action(AccessibleAction::Increment, move |_, janela, cx| {
                    somar(escala.encaixar(valor + escala.passo), janela, cx);
                })
                .on_a11y_action(AccessibleAction::Decrement, move |_, janela, cx| {
                    tirar(escala.encaixar(valor - escala.passo), janela, cx);
                })
                .on_a11y_action(AccessibleAction::SetValue, move |novo, janela, cx| {
                    if let Some(ActionData::NumericValue(novo)) = novo {
                        escrever(escala.encaixar(*novo as f32), janela, cx);
                    }
                })
                .on_key_down(move |evento, janela, cx| {
                    if let Some(novo) = escala.pela_tecla(evento, valor) {
                        if novo != valor {
                            acao(novo, janela, cx);
                        }
                        cx.stop_propagation();
                    }
                })
            })
    }
}

#[cfg(test)]
mod testes {
    use gpui::{point, size};

    use super::*;

    const ESCALA: Escala = Escala {
        menor: 120.0,
        maior: 320.0,
        passo: 10.0,
    };

    #[test]
    fn o_ponto_vira_valor_encaixado_no_passo() {
        let area = Bounds::new(point(px(50.0), px(0.0)), size(px(212.0), px(28.0)));
        let em = |x: f32| ESCALA.no_ponto(px(x), area);
        assert_eq!((em(0.0), em(56.0)), (120.0, 120.0));
        assert_eq!(em(156.0), 220.0);
        assert_eq!(em(160.0), 220.0);
        assert_eq!((em(256.0), em(999.0)), (320.0, 320.0));
    }

    #[test]
    fn faixa_de_um_valor_so_nao_quebra() {
        let escala = Escala {
            menor: 5.0,
            maior: 5.0,
            passo: 1.0,
        };
        assert_eq!((escala.fracao(5.0), escala.encaixar(9.0)), (0.0, 5.0));
    }
}
