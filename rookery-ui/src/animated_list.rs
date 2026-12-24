use std::collections::HashMap;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, Entity, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Size, Styled, Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, duration, radius, space};

use crate::motion::clock::{agora, na_batida, no_proximo_quadro, parado};
use crate::motion::painting::pintar_celulas;
use crate::motion::playback::{Deslize, Marcha};
use crate::motion::unravel::Desfiado;

const MAIOR_EXCLUSAO: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eixo {
    Deitado,
    EmPe,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Corpo {
    tamanho: Size<Pixels>,
    cor: Color,
}

#[derive(Clone, Debug, PartialEq)]
struct Fantasma {
    chave: ElementId,
    corpo: Corpo,
    marcha: Marcha,
}

impl Fantasma {
    fn fechamento(&self) -> Deslize {
        Deslize::novo(duration::SLIDE, self.marcha.fim())
    }

    fn sobra(&self, agora: Instant) -> f32 {
        if agora < self.marcha.fim() {
            1.0
        } else {
            1.0 - self.fechamento().andado(curve::SPRING, agora)
        }
    }
}

#[derive(Default)]
struct Memoria {
    ordem: Vec<ElementId>,
    corpos: HashMap<ElementId, Corpo>,
    saindo: Vec<Fantasma>,
}

#[derive(Clone, Debug, PartialEq)]
enum Lugar {
    Peca(ElementId),
    Saindo(ElementId),
}

impl Memoria {
    fn conferir(&mut self, chaves: &[ElementId], agora: Instant, parado: bool) -> Vec<Lugar> {
        self.saindo.retain(|fantasma| {
            !fantasma.fechamento().acabou(agora) && !chaves.contains(&fantasma.chave)
        });
        let sairam: Vec<ElementId> = self
            .ordem
            .iter()
            .filter(|chave| !chaves.contains(chave) && !self.sai(chave))
            .cloned()
            .collect();
        if !parado && sairam.len() <= MAIOR_EXCLUSAO {
            for chave in sairam {
                if let Some(corpo) = self.corpos.remove(&chave) {
                    self.saindo.push(Fantasma {
                        chave,
                        corpo,
                        marcha: Marcha::nova(duration::CONTENT, agora),
                    });
                }
            }
        }
        let lugares = self.misturar(chaves);
        self.ordem = lugares
            .iter()
            .map(|lugar| match lugar {
                Lugar::Peca(chave) | Lugar::Saindo(chave) => chave.clone(),
            })
            .collect();
        lugares
    }

    fn sai(&self, chave: &ElementId) -> bool {
        self.saindo.iter().any(|fantasma| fantasma.chave == *chave)
    }

    fn misturar(&self, chaves: &[ElementId]) -> Vec<Lugar> {
        let mut lugares: Vec<Lugar> = chaves.iter().cloned().map(Lugar::Peca).collect();
        for (posicao, chave) in self.ordem.iter().enumerate() {
            if !self.sai(chave) {
                continue;
            }
            let vizinha = self.ordem[posicao + 1..]
                .iter()
                .find_map(|depois| {
                    lugares
                        .iter()
                        .position(|lugar| *lugar == Lugar::Peca(depois.clone()))
                })
                .unwrap_or(lugares.len());
            lugares.insert(vizinha, Lugar::Saindo(chave.clone()));
        }
        lugares
    }
}

#[derive(IntoElement)]
pub struct Fila {
    id: ElementId,
    eixo: Eixo,
    vao: f32,
    raio: f32,
    pecas: Vec<(ElementId, Color, AnyElement)>,
}

impl Fila {
    pub fn nova(id: impl Into<ElementId>, eixo: Eixo) -> Self {
        Self {
            id: id.into(),
            eixo,
            vao: space::S4,
            raio: radius::CELL,
            pecas: Vec::new(),
        }
    }

    pub fn vao(mut self, vao: f32) -> Self {
        self.vao = vao;
        self
    }

    pub fn raio(mut self, raio: f32) -> Self {
        self.raio = raio;
        self
    }

    pub fn peca(mut self, chave: impl Into<ElementId>, cor: Color, peca: impl IntoElement) -> Self {
        self.pecas
            .push((chave.into(), cor, peca.into_any_element()));
        self
    }
}

fn com_folga(peca: Div, eixo: Eixo, folga: f32) -> Div {
    match eixo {
        Eixo::Deitado => peca.mr(px(folga)),
        Eixo::EmPe => peca.mb(px(folga)),
    }
}

fn viva(chave: ElementId, cor: Color, peca: AnyElement, memoria: &Entity<Memoria>) -> Div {
    let memoria = memoria.clone();
    let medir = canvas(
        move |area, _, cx| {
            memoria.update(cx, |memoria, _| {
                let corpo = Corpo {
                    tamanho: area.size,
                    cor,
                };
                memoria.corpos.insert(chave, corpo);
            });
        },
        |_, (), _, _| {},
    );
    div()
        .relative()
        .child(medir.absolute().inset(px(0.0)))
        .child(peca)
}

fn desenhar_fantasma(fantasma: &Fantasma, fila: (Eixo, f32, f32), agora: Instant) -> Div {
    let (eixo, vao, raio) = fila;
    let Corpo { tamanho, cor } = fantasma.corpo;
    let marcha = fantasma.marcha;
    let corpo = canvas(
        |_, _, _| (),
        move |area, (), janela, _| {
            if marcha.acabou(agora) {
                return;
            }
            let area = Bounds::new(area.origin, tamanho);
            let desfiado = Desfiado::novo(area, marcha.batida(agora));
            pintar_celulas(area, raio, cor, |celula| desfiado.resta(celula), janela);
            desfiado.pintar_queda(area, cor, janela);
        },
    );
    let (ao_longo, ao_lado) = match eixo {
        Eixo::Deitado => (tamanho.width, tamanho.height),
        Eixo::EmPe => (tamanho.height, tamanho.width),
    };
    let sobra = (f32::from(ao_longo) + vao) * fantasma.sobra(agora);
    let peca = com_folga(div().relative().flex_none(), eixo, sobra.min(0.0))
        .child(corpo.absolute().size_full());
    match eixo {
        Eixo::Deitado => peca.w(px(sobra.max(0.0))).h(ao_lado),
        Eixo::EmPe => peca.h(px(sobra.max(0.0))).w(ao_lado),
    }
}

impl RenderOnce for Fila {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let memoria = janela.use_keyed_state(self.id.clone(), cx, |_, _| Memoria::default());
        let (agora, parado) = (agora(cx), parado(cx));
        let chaves: Vec<ElementId> = self
            .pecas
            .iter()
            .map(|(chave, _, _)| chave.clone())
            .collect();
        let (lugares, saindo) = memoria.update(cx, |memoria, _| {
            let lugares = memoria.conferir(&chaves, agora, parado);
            (lugares, memoria.saindo.clone())
        });
        if saindo.iter().any(|fantasma| fantasma.marcha.acabou(agora)) {
            no_proximo_quadro(janela);
        }
        let proxima = saindo
            .iter()
            .filter_map(|fantasma| fantasma.marcha.proxima(agora))
            .min();
        na_batida(proxima, janela, cx);
        let (eixo, vao, raio) = (self.eixo, self.vao, self.raio);
        let mut pecas = self.pecas.into_iter();
        let desenhadas = lugares.into_iter().filter_map(|lugar| match lugar {
            Lugar::Peca(_) => pecas
                .next()
                .map(|(chave, cor, peca)| com_folga(viva(chave, cor, peca, &memoria), eixo, vao)),
            Lugar::Saindo(chave) => saindo
                .iter()
                .find(|fantasma| fantasma.chave == chave)
                .map(|fantasma| desenhar_fantasma(fantasma, (eixo, vao, raio), agora)),
        });
        let desenhadas: Vec<Div> = desenhadas.collect();
        div()
            .id(self.id)
            .flex()
            .map(|fila| match eixo {
                Eixo::Deitado => fila.flex_wrap().items_start().gap_y(px(vao)),
                Eixo::EmPe => fila.flex_col(),
            })
            .children(desenhadas)
    }
}

#[cfg(test)]
mod testes {
    use gpui::size;
    use rookery_tokens::neutral;

    use super::*;

    fn chaves(nomes: &[&'static str]) -> Vec<ElementId> {
        nomes.iter().map(|nome| ElementId::from(*nome)).collect()
    }

    fn com(nomes: &[&'static str], agora: Instant) -> Memoria {
        let mut memoria = Memoria::default();
        for chave in chaves(nomes) {
            let corpo = Corpo {
                tamanho: size(px(40.0), px(20.0)),
                cor: neutral::N300,
            };
            memoria.corpos.insert(chave, corpo);
        }
        memoria.conferir(&chaves(nomes), agora, false);
        memoria
    }

    fn escrita(lugares: &[Lugar]) -> Vec<String> {
        lugares
            .iter()
            .map(|lugar| match lugar {
                Lugar::Peca(chave) => chave.to_string(),
                Lugar::Saindo(chave) => format!("-{chave}"),
            })
            .collect()
    }

    #[test]
    fn quem_sai_guarda_o_lugar_ate_os_vizinhos_fecharem() {
        let inicio = Instant::now();
        let mut memoria = com(&["a", "b", "c"], inicio);
        let sem_b = chaves(&["a", "c"]);
        let ver = |memoria: &mut Memoria, agora| escrita(&memoria.conferir(&sem_b, agora, false));
        assert_eq!(ver(&mut memoria, inicio), ["a", "-b", "c"]);
        let fechando = inicio + duration::CONTENT + duration::SLIDE / 4;
        assert_eq!(ver(&mut memoria, fechando), ["a", "-b", "c"]);
        assert!(memoria.saindo[0].sobra(fechando) < 1.0);
        let fim = inicio + duration::CONTENT + duration::SLIDE * 2;
        assert_eq!(ver(&mut memoria, fim), ["a", "c"]);
    }

    #[test]
    fn dois_que_saem_juntos_mantem_a_ordem() {
        let inicio = Instant::now();
        let mut memoria = com(&["a", "b", "c", "d"], inicio);
        let lugares = memoria.conferir(&chaves(&["a", "d"]), inicio, false);
        assert_eq!(escrita(&lugares), ["a", "-b", "-c", "d"]);
        let mut memoria = com(&["a", "b"], inicio);
        let lugares = memoria.conferir(&chaves(&["a"]), inicio, false);
        assert_eq!(escrita(&lugares), ["a", "-b"]);
    }

    #[test]
    fn exclusao_grande_ou_movimento_reduzido_some_de_uma_vez() {
        let inicio = Instant::now();
        let nomes = [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13",
        ];
        let mut memoria = com(&nomes, inicio);
        assert!(memoria.conferir(&[], inicio, false).is_empty());
        let mut memoria = com(&["a", "b"], inicio);
        let lugares = memoria.conferir(&chaves(&["a"]), inicio, true);
        assert_eq!(escrita(&lugares), ["a"]);
    }
}
