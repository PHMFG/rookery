use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, Entity, IntoElement, Pixels, Styled, Window, canvas, point, px, size,
};
use rookery_tokens::{Color, curve, duration};

use crate::motion::clock::{agora, no_proximo_quadro, parado};
use crate::motion::curve::{andado, entre};
use crate::motion::painting::pintar_liso;
use crate::motion::playback::fracao;

const ATRASO: Duration = Duration::from_millis(67);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pontas {
    esquerda: f32,
    direita: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pulo {
    de: Pontas,
    desde: Instant,
}

#[derive(Default)]
pub(crate) struct Marcador {
    opcoes: Vec<Bounds<Pixels>>,
    escolhida: Option<usize>,
    pulo: Option<Pulo>,
}

fn pontas_de(opcao: Bounds<Pixels>) -> Pontas {
    Pontas {
        esquerda: f32::from(opcao.left()),
        direita: f32::from(opcao.right()),
    }
}

fn no_meio_do_pulo(de: Pontas, para: Pontas, passou: Duration) -> Pontas {
    let da_frente = andado(curve::EASE_OUT, fracao(passou, duration::SWAP));
    let (atrasado, restante) = (
        passou.saturating_sub(ATRASO),
        duration::SWAP.saturating_sub(ATRASO),
    );
    let de_tras = andado(curve::SPRING, fracao(atrasado, restante));
    let (esquerda, direita) = if para.esquerda >= de.esquerda {
        (de_tras, da_frente)
    } else {
        (da_frente, de_tras)
    };
    Pontas {
        esquerda: entre(de.esquerda, para.esquerda, esquerda),
        direita: entre(de.direita, para.direita, direita),
    }
}

impl Marcador {
    fn trilha(&self) -> Option<Pontas> {
        let todas = self.opcoes.iter().copied().map(pontas_de);
        todas.reduce(|a, b| Pontas {
            esquerda: a.esquerda.min(b.esquerda),
            direita: a.direita.max(b.direita),
        })
    }

    fn pontas(&self, agora: Instant) -> Option<Pontas> {
        let para = pontas_de(*self.opcoes.get(self.escolhida?)?);
        let trilha = self.trilha()?;
        let pontas = match self.pulo {
            Some(pulo) => {
                no_meio_do_pulo(pulo.de, para, agora.saturating_duration_since(pulo.desde))
            }
            None => para,
        };
        Some(Pontas {
            esquerda: pontas.esquerda.max(trilha.esquerda),
            direita: pontas.direita.min(trilha.direita),
        })
    }

    fn escolher(&mut self, escolhida: usize, agora: Instant, parado: bool) {
        if self.escolhida != Some(escolhida) {
            self.pulo = self
                .pontas(agora)
                .filter(|_| !parado)
                .map(|de| Pulo { de, desde: agora });
            self.escolhida = Some(escolhida);
        }
        self.pulo = self
            .pulo
            .filter(|pulo| agora.saturating_duration_since(pulo.desde) < duration::SWAP);
    }
}

#[derive(Clone)]
pub(crate) struct Salto {
    marcador: Entity<Marcador>,
}

impl Salto {
    pub fn da(id: ElementId, janela: &mut Window, cx: &mut App) -> Self {
        Self {
            marcador: janela.use_keyed_state(id, cx, |_, _| Marcador::default()),
        }
    }

    pub fn medir_opcao(&self, indice: usize) -> impl IntoElement + use<> {
        let marcador = self.marcador.clone();
        canvas(
            move |area, _, cx| {
                marcador.update(cx, |marcador, _| {
                    marcador.opcoes.truncate(indice);
                    marcador.opcoes.push(area);
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset(px(0.0))
    }

    pub fn marca(&self, escolhida: usize, raio: f32, cor: Color) -> impl IntoElement + use<> {
        let marcador = self.marcador.clone();
        canvas(
            |_, _, _| (),
            move |_, (), janela, cx| {
                let (agora, parado) = (agora(cx), parado(cx));
                let (lugar, pulando) = marcador.update(cx, |marcador, _| {
                    marcador.escolher(escolhida, agora, parado);
                    (marcador.lugar(agora), marcador.pulo.is_some())
                });
                if let Some(lugar) = lugar {
                    pintar_liso(lugar, raio, cor, janela);
                }
                if pulando {
                    no_proximo_quadro(janela);
                }
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

impl Marcador {
    fn lugar(&self, agora: Instant) -> Option<Bounds<Pixels>> {
        let opcao = *self.opcoes.get(self.escolhida?)?;
        let pontas = self.pontas(agora)?;
        Some(Bounds::new(
            point(px(pontas.esquerda), opcao.top()),
            size(px(pontas.direita - pontas.esquerda), opcao.size.height),
        ))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn marcador(inicio: Instant) -> Marcador {
        let opcoes = [10.0, 40.0, 70.0]
            .map(|x| Bounds::new(point(px(x), px(4.0)), size(px(28.0), px(20.0))));
        let mut marcador = Marcador {
            opcoes: opcoes.to_vec(),
            ..Marcador::default()
        };
        marcador.escolher(0, inicio, false);
        marcador
    }

    fn largura(marcador: &Marcador, agora: Instant) -> f32 {
        marcador
            .lugar(agora)
            .map_or(0.0, |lugar| f32::from(lugar.size.width))
    }

    #[test]
    fn ao_nascer_a_marca_ja_esta_no_lugar() {
        let inicio = Instant::now();
        let marcador = marcador(inicio);
        assert_eq!(marcador.lugar(inicio), Some(marcador.opcoes[0]));
        assert!(marcador.pulo.is_none());
    }

    #[test]
    fn a_marca_estica_no_caminho_encolhe_ao_chegar_e_nao_sai_da_trilha() {
        let inicio = Instant::now();
        let mut marcador = marcador(inicio);
        marcador.escolher(2, inicio, false);
        let larguras: Vec<f32> = (0..=46)
            .map(|passo| largura(&marcador, inicio + Duration::from_millis(passo * 10)))
            .collect();
        assert!(larguras.iter().copied().fold(0.0, f32::max) > 50.0);
        assert!(larguras.iter().copied().fold(99.0, f32::min) < 27.0);
        for passo in 0..=46 {
            let lugar = marcador
                .lugar(inicio + Duration::from_millis(passo * 10))
                .expect("a marca tem lugar");
            assert!(lugar.left() >= px(10.0) && lugar.right() <= px(98.0));
        }
        marcador.escolher(2, inicio + duration::SWAP, false);
        assert!(marcador.pulo.is_none());
        assert_eq!(
            marcador.lugar(inicio + duration::SWAP),
            Some(marcador.opcoes[2])
        );
    }

    #[test]
    fn trocar_no_meio_continua_de_onde_a_marca_esta() {
        let inicio = Instant::now();
        let mut marcador = marcador(inicio);
        marcador.escolher(2, inicio, false);
        let meio = inicio + Duration::from_millis(150);
        let antes = marcador.lugar(meio);
        marcador.escolher(0, meio, false);
        assert_eq!(marcador.lugar(meio), antes);
    }

    #[test]
    fn com_movimento_reduzido_a_marca_aparece_na_nova_opcao() {
        let inicio = Instant::now();
        let mut marcador = marcador(inicio);
        marcador.escolher(1, inicio, true);
        assert_eq!(marcador.lugar(inicio), Some(marcador.opcoes[1]));
    }
}
