use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Bounds, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Task, Window,
    canvas, div, point, px, size,
};
use rookery_tokens::{Color, cell, curve, duration, front, radius, space, text};

use crate::appearance::{ComTema, tinta};
use crate::control::parte;
use crate::label::Texto;
use crate::motion::bands::Celula;
use crate::motion::clock::{esperando, parado};
use crate::motion::curve::andado;
use crate::motion::front::na_faixa;
use crate::motion::painting::{pintar_celulas, pintar_liso};
use crate::motion::playback::{batidas, volta};
use crate::tile_layout::Disposicao;

const ANTES_DE_APARECER: Duration = Duration::from_millis(500);
const ANTES_DE_EXPLICAR: Duration = Duration::from_secs(5);
const QUADRADOS: [f32; 1] = [1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Paciencia {
    Curta,
    Mostrar,
    Explicar,
}

pub(crate) struct Demora {
    paciencia: Paciencia,
    _relogio: Task<()>,
}

impl Demora {
    fn nova(cx: &mut Context<Self>) -> Self {
        let relogio = cx.spawn(async move |demora, cx| {
            for (espera, paciencia) in [
                (ANTES_DE_APARECER, Paciencia::Mostrar),
                (
                    ANTES_DE_EXPLICAR.saturating_sub(ANTES_DE_APARECER),
                    Paciencia::Explicar,
                ),
            ] {
                cx.background_executor().timer(espera).await;
                let peca_saiu = demora
                    .update(cx, |demora: &mut Self, cx| {
                        demora.paciencia = paciencia;
                        cx.notify();
                    })
                    .is_err();
                if peca_saiu {
                    return;
                }
            }
        });
        Self {
            paciencia: Paciencia::Curta,
            _relogio: relogio,
        }
    }

    pub fn da(id: ElementId, janela: &mut Window, cx: &mut App) -> Paciencia {
        let demora: Entity<Self> = janela.use_keyed_state(id, cx, |_, cx| Self::nova(cx));
        let paciencia = demora.read(cx).paciencia;
        if parado(cx) && paciencia >= Paciencia::Mostrar {
            Paciencia::Explicar
        } else {
            paciencia
        }
    }
}

fn meio_da_faixa(decorrido: Duration, celulas: f32) -> f32 {
    let batida = volta(decorrido, duration::WAIT);
    let andado = andado(curve::S, batida as f32 / batidas(duration::WAIT) as f32);
    andado * (celulas + 2.0 * front::MEDIUM) - front::MEDIUM
}

pub(crate) fn pintar_respiro(
    area: Bounds<Pixels>,
    raio: f32,
    [liso, faixa]: [Color; 2],
    decorrido: Option<Duration>,
    janela: &mut Window,
) {
    pintar_liso(area, raio, liso, janela);
    let Some(decorrido) = decorrido else {
        return;
    };
    let palco = janela.content_mask().bounds;
    let em_celulas = |tamanho: Pixels| f32::from(tamanho) / cell::MOTION;
    let meio = meio_da_faixa(decorrido, em_celulas(palco.size.width));
    let recuo = em_celulas(area.left() - palco.left());
    let acesa = |celula: Celula| {
        let distancia = recuo + celula.coluna as f32 + 0.5 - meio;
        na_faixa(distancia, celula, front::MEDIUM)
    };
    pintar_celulas(area, raio, faixa, acesa, janela);
}

#[derive(IntoElement)]
pub struct CartaoEmEspera {
    id: ElementId,
    altura: f32,
    frase: Option<SharedString>,
}

impl CartaoEmEspera {
    pub fn novo(id: impl Into<ElementId>, altura: f32) -> Self {
        Self {
            id: id.into(),
            altura,
            frase: None,
        }
    }

    pub fn dizer(mut self, frase: impl Into<SharedString>) -> Self {
        self.frase = Some(frase.into());
        self
    }
}

impl RenderOnce for CartaoEmEspera {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let paciencia = Demora::da(self.id.clone(), janela, cx);
        let tema = cx.tema();
        let cores = [tema.background.control, tema.background.control_hover];
        let respiro = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let decorrido = esperando(janela, cx);
                pintar_respiro(area, radius::CONTROL, cores, decorrido, janela);
            },
        );
        let aparece = paciencia >= Paciencia::Mostrar;
        let dita = self.frase.clone();
        let frase = self.frase.filter(|_| paciencia == Paciencia::Explicar);
        div()
            .id(parte(&self.id, "cartao"))
            .when_some(dita, |cartao, frase| {
                cartao.role(Role::Status).aria_label(frase)
            })
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(self.altura))
            .p(px(space::S8))
            .children(aparece.then(|| respiro.absolute().inset(px(0.0))))
            .children(frase.map(|frase| {
                div().relative().min_w_0().child(
                    Texto::novo(frase, text::LABEL_SMALL)
                        .mudo()
                        .cor(tema.text.medium),
                )
            }))
    }
}

const PROPORCOES: [f32; 7] = [1.0, 1.35, 0.7, 1.2, 0.9, 0.65, 1.1];
const CARTOES_DA_GRADE: usize = 60;

#[derive(IntoElement)]
pub(crate) struct GradeEmEspera {
    id: ElementId,
    coluna: f32,
    frase: SharedString,
    proporcoes: &'static [f32],
}

impl GradeEmEspera {
    pub fn nova(id: impl Into<ElementId>, coluna: f32, frase: SharedString) -> Self {
        Self {
            id: id.into(),
            coluna,
            frase,
            proporcoes: &PROPORCOES,
        }
    }

    pub fn em_quadrados(mut self) -> Self {
        self.proporcoes = &QUADRADOS;
        self
    }
}

impl RenderOnce for GradeEmEspera {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let paciencia = Demora::da(self.id, janela, cx);
        let (tema, coluna, proporcoes) = (cx.tema(), self.coluna, self.proporcoes);
        let cores = [tema.background.control, tema.background.control_hover];
        let cartoes = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let largura = f32::from(area.size.width) - 2.0 * space::S12;
                let alturas =
                    (0..CARTOES_DA_GRADE).map(|indice| proporcoes[indice % proporcoes.len()]);
                let disposicao = Disposicao::calcular(alturas, largura, coluna, space::S12);
                let decorrido = esperando(janela, cx);
                let fim = f64::from(f32::from(area.size.height));
                for lugar in disposicao.na_faixa(0.0..fim) {
                    let canto = point(px(lugar.x + space::S12), px(lugar.topo as f32 + space::S12));
                    let cartao = Bounds::new(
                        area.origin + canto,
                        size(px(lugar.largura), px(lugar.altura)),
                    );
                    pintar_respiro(cartao, radius::CONTROL, cores, decorrido, janela);
                }
            },
        );
        let explica = paciencia == Paciencia::Explicar;
        div()
            .id("grade-em-espera")
            .role(Role::Status)
            .aria_label(self.frase.clone())
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .children((paciencia >= Paciencia::Mostrar).then(|| cartoes.absolute().inset(px(0.0))))
            .children(explica.then(|| {
                div()
                    .relative()
                    .p(px(space::S8))
                    .rounded(px(radius::CONTROL))
                    .bg(tinta(tema.background.panel))
                    .child(
                        Texto::novo(self.frase, text::BODY_MEDIUM)
                            .mudo()
                            .cor(tema.text.medium),
                    )
            }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_faixa_comeca_e_termina_fora_dos_cartoes() {
        let em = |batida: u32| meio_da_faixa(duration::BEAT * batida, 100.0);
        assert_eq!(em(0), -8.0);
        assert!(em(83) > 107.0);
        assert_eq!(em(84), em(0));
    }

    #[test]
    fn a_faixa_entra_devagar_e_cruza_rapido() {
        let em = |batida: u32| meio_da_faixa(duration::BEAT * batida, 100.0);
        assert!(em(10) - em(0) < 5.0);
        assert!(em(45) - em(35) > 20.0);
    }
}
