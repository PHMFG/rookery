use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::{ActionData, Orientation};
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, App, Bounds, Context, Div, ElementId, Entity, Hitbox, HitboxBehavior,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, Stateful, StatefulInteractiveElement,
    Styled, Task, Window, canvas, div, point, px, size,
};
use rookery_tokens::{radius, space};

use crate::appearance::ComTema;
use crate::control::parte;
use crate::motion::painting::pintar_liso;

const PARADA: f32 = 4.0;
const COM_O_MOUSE: f32 = 8.0;
const FOLGA: f32 = space::S2;
pub(crate) const LARGURA: f32 = COM_O_MOUSE + 2.0 * FOLGA;
const MENOR_PEGADOR: f32 = 24.0;
const SOME_DEPOIS: Duration = Duration::from_millis(1000);

type AoRolar = Rc<dyn Fn(f64, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolagem {
    pub posicao: f64,
    pub visivel: f64,
    pub total: f64,
}

impl Rolagem {
    fn sobra(self) -> f64 {
        (self.total - self.visivel).max(0.0)
    }

    fn pegador(self, trilho: f32) -> (f32, f32) {
        let parte = (self.visivel / self.total.max(1.0)) as f32;
        let tamanho = (trilho * parte).max(MENOR_PEGADOR).min(trilho);
        let andado = (self.posicao / self.sobra().max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
        ((trilho - tamanho) * andado, tamanho)
    }

    fn com_o_pegador_em(self, topo: f32, trilho: f32) -> f64 {
        let (_, tamanho) = self.pegador(trilho);
        let percurso = (trilho - tamanho).max(1.0);
        f64::from((topo / percurso).clamp(0.0, 1.0)) * self.sobra()
    }
}

#[derive(Default)]
struct Barra {
    posicao: Option<f64>,
    mexeu: Option<Task<()>>,
    pegada: Option<Pixels>,
    em_cima: bool,
}

impl Barra {
    fn acompanhar(&mut self, posicao: f64, cx: &mut Context<Self>) {
        if self.posicao.is_some_and(|antes| antes != posicao) {
            self.mexeu = Some(cx.spawn(async move |barra, cx| {
                cx.background_executor().timer(SOME_DEPOIS).await;
                let _peca_saiu = barra.update(cx, |barra, cx| {
                    barra.mexeu = None;
                    cx.notify();
                });
            }));
        }
        self.posicao = Some(posicao);
    }

    fn a_vista(&self) -> bool {
        self.mexeu.is_some() || self.pegada.is_some() || self.em_cima
    }
}

#[derive(Clone)]
enum Fonte {
    Medida(Rolagem),
    Alca(ScrollHandle),
}

impl Fonte {
    fn ler(&self) -> Rolagem {
        match self {
            Self::Medida(rolagem) => *rolagem,
            Self::Alca(alca) => {
                let visivel = f64::from(f32::from(alca.bounds().size.height));
                Rolagem {
                    posicao: f64::from(-f32::from(alca.offset().y)),
                    visivel,
                    total: visivel + f64::from(f32::from(alca.max_offset().y)),
                }
            }
        }
    }
}

#[derive(IntoElement)]
pub struct BarraDeRolagem {
    id: ElementId,
    fonte: Fonte,
    ao_rolar: Option<AoRolar>,
    muda: bool,
}

impl BarraDeRolagem {
    pub fn nova(id: impl Into<ElementId>, rolagem: Rolagem) -> Self {
        Self {
            id: id.into(),
            fonte: Fonte::Medida(rolagem),
            ao_rolar: None,
            muda: false,
        }
    }

    pub fn da_alca(id: impl Into<ElementId>, alca: &ScrollHandle) -> Self {
        let rolar = alca.clone();
        Self {
            id: id.into(),
            fonte: Fonte::Alca(alca.clone()),
            ao_rolar: None,
            muda: false,
        }
        .ao_rolar(move |posicao, janela, _| {
            rolar.set_offset(point(rolar.offset().x, px(-posicao as f32)));
            janela.refresh();
        })
    }

    pub(crate) fn muda(mut self) -> Self {
        self.muda = true;
        self
    }

    pub fn ao_rolar(mut self, acao: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.ao_rolar = Some(Rc::new(acao));
        self
    }
}

struct Desenho {
    rolagem: Rolagem,
    trilho: Bounds<Pixels>,
    pegador: Bounds<Pixels>,
    alvo: Hitbox,
}

fn medir(
    area: Bounds<Pixels>,
    rolagem: Rolagem,
    barra: &Entity<Barra>,
    janela: &mut Window,
    cx: &mut App,
) -> Option<Desenho> {
    let trilho = area.dilate(px(-FOLGA));
    if rolagem.sobra() < 1.0 || trilho.size.height <= px(0.0) {
        return None;
    }
    let fixa = !cx.should_auto_hide_scrollbars();
    let (a_vista, larga) = barra.update(cx, |barra, cx| {
        barra.acompanhar(rolagem.posicao, cx);
        (
            fixa || barra.a_vista(),
            barra.em_cima || barra.pegada.is_some(),
        )
    });
    if !a_vista {
        return None;
    }
    let largura = px(if larga { COM_O_MOUSE } else { PARADA });
    let (topo, tamanho) = rolagem.pegador(f32::from(trilho.size.height));
    let pegador = Bounds::new(
        point(trilho.right() - largura, trilho.top() + px(topo)),
        size(largura, px(tamanho)),
    );
    let alvo = janela.insert_hitbox(area, HitboxBehavior::BlockMouseExceptScroll);
    Some(Desenho {
        rolagem,
        trilho,
        pegador,
        alvo,
    })
}

impl Desenho {
    fn posicao_em(&self, y: Pixels, pegada: Pixels) -> f64 {
        self.rolagem.com_o_pegador_em(
            f32::from(y - pegada - self.trilho.top()),
            f32::from(self.trilho.size.height),
        )
    }

    fn ouvir(self, barra: Entity<Barra>, acao: AoRolar, janela: &mut Window, cx: &App) {
        let desenho = Rc::new(self);
        let pegada = barra.read(cx).pegada;
        let em_cima = barra.read(cx).em_cima;
        let (medida, da_barra, ao_apertar) = (Rc::clone(&desenho), barra.clone(), Rc::clone(&acao));
        janela.on_mouse_event(move |evento: &MouseDownEvent, fase, janela, cx| {
            let na_barra = evento.button == MouseButton::Left && medida.alvo.is_hovered(janela);
            if !fase.bubble() || !na_barra {
                return;
            }
            let no_pegador = medida.pegador.contains(&evento.position);
            let pegada = if no_pegador {
                evento.position.y - medida.pegador.top()
            } else {
                medida.pegador.size.height / 2.0
            };
            da_barra.update(cx, |barra, cx| {
                barra.pegada = Some(pegada);
                cx.notify();
            });
            if !no_pegador {
                ao_apertar(medida.posicao_em(evento.position.y, pegada), janela, cx);
            }
            janela.prevent_default();
            cx.stop_propagation();
        });
        let (medida, da_barra) = (Rc::clone(&desenho), barra.clone());
        janela.on_mouse_event(move |evento: &MouseMoveEvent, fase, janela, cx| {
            if !fase.capture() {
                return;
            }
            if let Some(pegada) = pegada
                && evento.pressed_button == Some(MouseButton::Left)
            {
                acao(medida.posicao_em(evento.position.y, pegada), janela, cx);
            }
            let agora = medida.alvo.is_hovered(janela);
            if agora != em_cima {
                da_barra.update(cx, |barra, cx| {
                    barra.em_cima = agora;
                    cx.notify();
                });
            }
        });
        if pegada.is_some() {
            janela.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| {
                if fase.capture() {
                    barra.update(cx, |barra, cx| {
                        barra.pegada = None;
                        cx.notify();
                    });
                }
            });
        }
    }
}

fn acessivel(peca: Stateful<Div>, rolagem: Rolagem, acao: Option<AoRolar>) -> Stateful<Div> {
    peca.role(Role::ScrollBar)
        .aria_label("Rolagem")
        .aria_orientation(Orientation::Vertical)
        .aria_numeric_value(rolagem.posicao)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(rolagem.sobra())
        .when_some(acao, |peca, acao| {
            peca.on_a11y_action(AccessibleAction::SetValue, move |valor, janela, cx| {
                if let Some(ActionData::NumericValue(valor)) = valor {
                    acao(valor.clamp(0.0, rolagem.sobra()), janela, cx);
                }
            })
        })
}

impl RenderOnce for BarraDeRolagem {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let barra = janela.use_keyed_state(parte(&self.id, "barra"), cx, |_, _| Barra::default());
        let (fonte, acao) = (self.fonte.clone(), self.ao_rolar.clone());
        let da_barra = barra.clone();
        let desenho = canvas(
            move |area, janela, cx| medir(area, fonte.ler(), &da_barra, janela, cx),
            move |_, desenho, janela, cx| {
                let Some(desenho) = desenho else {
                    return;
                };
                let cor = cx.tema().border.strong;
                pintar_liso(desenho.pegador, radius::CELL, cor, janela);
                if let Some(acao) = acao {
                    desenho.ouvir(barra, acao, janela, cx);
                }
            },
        );
        let rolagem = self.fonte.ler();
        let peca = div()
            .id(self.id)
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(px(LARGURA))
            .child(desenho.size_full());
        if self.muda || rolagem.sobra() < 1.0 {
            return peca;
        }
        acessivel(peca, rolagem, self.ao_rolar)
    }
}

pub(crate) fn alca_de_rolagem(id: ElementId, janela: &mut Window, cx: &mut App) -> ScrollHandle {
    janela
        .use_keyed_state(id, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}

#[cfg(test)]
mod testes {
    use super::*;

    const LONGA: Rolagem = Rolagem {
        posicao: 0.0,
        visivel: 100.0,
        total: 1000.0,
    };

    #[test]
    fn o_pegador_mostra_a_parte_a_vista_e_o_lugar() {
        assert_eq!(LONGA.pegador(400.0), (0.0, 40.0));
        let no_fim = Rolagem {
            posicao: 900.0,
            ..LONGA
        };
        assert_eq!(no_fim.pegador(400.0), (360.0, 40.0));
    }

    #[test]
    fn lista_enorme_ainda_tem_pegador_que_da_para_pegar() {
        let enorme = Rolagem {
            posicao: 2_500_000.0,
            visivel: 700.0,
            total: 5_000_000.0,
        };
        let (topo, tamanho) = enorme.pegador(700.0);
        assert_eq!(tamanho, MENOR_PEGADOR);
        assert!((topo - 338.0).abs() < 0.5);
    }

    #[test]
    fn arrastar_o_pegador_leva_ao_mesmo_lugar() {
        let rolagem = Rolagem {
            posicao: 450.0,
            ..LONGA
        };
        let (topo, _) = rolagem.pegador(400.0);
        assert!((rolagem.com_o_pegador_em(topo, 400.0) - 450.0).abs() < 0.01);
        assert_eq!(rolagem.com_o_pegador_em(-50.0, 400.0), 0.0);
        assert_eq!(rolagem.com_o_pegador_em(9999.0, 400.0), 900.0);
    }
}
