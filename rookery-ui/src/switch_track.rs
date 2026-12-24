use std::time::Instant;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Styled, Window, canvas, point, px,
    size,
};
use rookery_tokens::{Color, curve, duration, front, height, radius, space};

use crate::appearance::ComTema;
use crate::motion::clock::{agora, na_batida, no_proximo_quadro, parado};
use crate::motion::curve::entre;
use crate::motion::front::{Avanco, Lado};
use crate::motion::painting::{grade_de, pintar_celulas, pintar_liso, recortar};
use crate::motion::playback::{Deslize, Marcha};
use crate::switch::Chave;

pub(crate) const LARGURA: f32 = 36.0;
const LADO_DA_CHAVE: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Corrida {
    de: f32,
    deslize: Deslize,
}

struct Rastro {
    chave: Chave,
    cor: Option<Marcha>,
    corrida: Option<Corrida>,
}

fn parada(chave: Chave) -> f32 {
    match chave {
        Chave::Desligada => space::S4,
        Chave::Ligada => LARGURA - space::S4 - LADO_DA_CHAVE,
    }
}

impl Rastro {
    fn em_repouso(chave: Chave) -> Self {
        Self {
            chave,
            cor: None,
            corrida: None,
        }
    }

    fn trocar(&mut self, chave: Chave, agora: Instant, parado: bool) {
        if parado {
            *self = Self::em_repouso(chave);
        } else if chave != self.chave {
            let de = self.posicao(agora);
            self.cor = Some(match self.cor {
                Some(mut cor) => {
                    cor.inverter(agora);
                    cor
                }
                None if chave == Chave::Ligada => Marcha::nova(duration::SWAP, agora),
                None => {
                    let mut cor = Marcha::no_fim(duration::SWAP, agora);
                    cor.inverter(agora);
                    cor
                }
            });
            self.corrida = Some(Corrida {
                de,
                deslize: Deslize::novo(duration::SWAP, agora),
            });
            self.chave = chave;
        }
        self.cor = self.cor.filter(|cor| !cor.acabou(agora));
        self.corrida = self
            .corrida
            .filter(|corrida| !corrida.deslize.acabou(agora));
    }

    fn posicao(&self, agora: Instant) -> f32 {
        let fim = parada(self.chave);
        self.corrida.map_or(fim, |corrida| {
            entre(
                corrida.de,
                fim,
                corrida.deslize.andado(curve::SPRING, agora),
            )
        })
    }

    fn andado(&self, agora: Instant) -> f32 {
        match (self.cor, self.chave) {
            (Some(cor), _) => cor.andado(curve::S, agora),
            (None, Chave::Desligada) => 0.0,
            (None, Chave::Ligada) => 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Cores {
    trilho: Color,
    chave: Color,
}

#[derive(IntoElement)]
pub(crate) struct Trilho {
    id: ElementId,
    chave: Chave,
}

impl Trilho {
    pub fn novo(id: ElementId, chave: Chave) -> Self {
        Self { id, chave }
    }
}

fn pintar(
    area: Bounds<Pixels>,
    (x, andado): (f32, f32),
    [desligada, ligada]: [Cores; 2],
    janela: &mut Window,
) {
    let lado = px(LADO_DA_CHAVE);
    let chave = Bounds::new(area.origin + point(px(x), px(space::S4)), size(lado, lado));
    let passou = Avanco::do_lado(Lado::Esquerda, front::SMALL, andado).na(grade_de(area));
    pintar_liso(area, radius::CONTROL, desligada.trilho, janela);
    pintar_celulas(area, radius::CONTROL, ligada.trilho, passou, janela);
    pintar_liso(chave, radius::CELL, desligada.chave, janela);
    recortar(area, passou, janela, |janela| {
        pintar_liso(chave, radius::CELL, ligada.chave, janela);
    });
}

impl RenderOnce for Trilho {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let chave = self.chave;
        let rastro = janela.use_keyed_state(self.id, cx, |_, _| Rastro::em_repouso(chave));
        let tema = cx.tema();
        let cores = [
            Cores {
                trilho: tema.border.strong,
                chave: tema.background.panel,
            },
            Cores {
                trilho: tema.accent,
                chave: tema.on_accent,
            },
        ];
        canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let (agora, parado) = (agora(cx), parado(cx));
                let (lugar, proxima, correndo) = rastro.update(cx, |rastro, _| {
                    rastro.trocar(chave, agora, parado);
                    (
                        (rastro.posicao(agora), rastro.andado(agora)),
                        rastro.cor.and_then(|cor| cor.proxima(agora)),
                        rastro.corrida.is_some(),
                    )
                });
                pintar(area, lugar, cores, janela);
                na_batida(proxima, janela, cx);
                if correndo {
                    no_proximo_quadro(janela);
                }
            },
        )
        .flex_none()
        .w(px(LARGURA))
        .h(px(height::CHIP))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_chave_passa_um_pouco_do_ponto_sem_encostar_na_borda() {
        let inicio = Instant::now();
        let mut rastro = Rastro::em_repouso(Chave::Desligada);
        rastro.trocar(Chave::Ligada, inicio, false);
        let posicoes: Vec<f32> = (0..=14)
            .map(|batida| rastro.posicao(inicio + duration::BEAT * batida))
            .collect();
        assert_eq!(posicoes[0], 4.0);
        assert!(posicoes.iter().any(|x| *x > 20.5));
        assert!(posicoes.iter().all(|x| *x + LADO_DA_CHAVE < LARGURA));
    }

    #[test]
    fn desligar_no_meio_volta_da_batida_e_do_lugar_em_que_estava() {
        let inicio = Instant::now();
        let mut rastro = Rastro::em_repouso(Chave::Desligada);
        rastro.trocar(Chave::Ligada, inicio, false);
        let meio = inicio + duration::BEAT * 5;
        let (x, cor) = (rastro.posicao(meio), rastro.andado(meio));
        rastro.trocar(Chave::Desligada, meio, false);
        assert_eq!(rastro.posicao(meio), x);
        assert!(rastro.andado(meio) < cor);
        let fim = meio + duration::SWAP;
        rastro.trocar(Chave::Desligada, fim, false);
        assert_eq!((rastro.posicao(fim), rastro.andado(fim)), (4.0, 0.0));
        assert!(rastro.cor.is_none() && rastro.corrida.is_none());
    }

    #[test]
    fn com_movimento_reduzido_a_chave_aparece_no_fim() {
        let inicio = Instant::now();
        let mut rastro = Rastro::em_repouso(Chave::Desligada);
        rastro.trocar(Chave::Ligada, inicio, true);
        assert_eq!((rastro.posicao(inicio), rastro.andado(inicio)), (20.0, 1.0));
    }
}
