use std::time::Instant;

use gpui::{App, Bounds, ElementId, IntoElement, Pixels, Styled, Window, canvas, point, px};
use rookery_tokens::{Cor, celula, curva, tempo};

use crate::camada::{Camada, Posicao, suspender};
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::curva::{andado, trecho};
use crate::movimento::marcha::{Marcha, batidas};
use crate::movimento::pintura::pintar_celula;
use crate::peca::Estado;

const FOLGA: f32 = 16.0;
const BATIDA_DA_ESTRELA_CHEIA: u32 = 4;
const DIRECOES: [(f32, f32); 4] = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
const PERTO: f32 = 2.5;
const LONGE: f32 = 5.5;
const CELULAS_DO_RAIO: u8 = 2;

pub(crate) struct Brilho {
    estado: Estado,
    marcha: Option<Marcha>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Momento {
    pub cheia: bool,
    marcha: Option<Marcha>,
}

impl Brilho {
    fn mudar(&mut self, estado: Estado, agora: Instant, parado: bool) {
        if estado != self.estado {
            let marcou = estado == Estado::Ativo && !parado;
            self.marcha = marcou.then(|| Marcha::nova(tempo::CONTEUDO, agora));
            self.estado = estado;
        }
        self.marcha = self.marcha.filter(|marcha| !marcha.acabou(agora));
    }

    fn momento(&self, agora: Instant) -> Momento {
        let cedo = self
            .marcha
            .is_some_and(|marcha| marcha.batida(agora) < BATIDA_DA_ESTRELA_CHEIA);
        Momento {
            cheia: self.estado == Estado::Ativo && !cedo,
            marcha: self.marcha,
        }
    }

    pub fn em(id: ElementId, estado: Estado, janela: &mut Window, cx: &mut App) -> Momento {
        let brilho = janela.use_keyed_state(id, cx, |_, _| Self {
            estado,
            marcha: None,
        });
        let (agora, parado) = (agora(cx), parado(cx));
        let momento = brilho.update(cx, |brilho, _| {
            brilho.mudar(estado, agora, parado);
            brilho.momento(agora)
        });
        let proxima = momento.marcha.and_then(|marcha| marcha.proxima(agora));
        na_batida(proxima, janela, cx);
        momento
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fagulha {
    Raio,
    Ponto,
}

fn fagulhas(tempo: f32) -> Vec<(Fagulha, f32, f32)> {
    let comeco = BATIDA_DA_ESTRELA_CHEIA as f32 / batidas(tempo::CONTEUDO) as f32;
    let parte = trecho(tempo, comeco, 1.0);
    if parte <= 0.0 || parte >= 1.0 {
        return Vec::new();
    }
    let distancia = PERTO + (LONGE - PERTO) * andado(curva::FREADA, parte);
    let inteiras = (f32::from(CELULAS_DO_RAIO) * (1.0 - parte) * 1.5).ceil() as u8;
    let raios = DIRECOES.into_iter().flat_map(move |(x, y)| {
        (0..inteiras.min(CELULAS_DO_RAIO)).map(move |celula| {
            let onde = distancia - f32::from(celula);
            (Fagulha::Raio, x * onde, y * onde)
        })
    });
    let pontos = DIRECOES
        .into_iter()
        .enumerate()
        .filter(move |(indice, _)| parte < 0.6 + 0.1 * *indice as f32)
        .map(move |(_, (x, y))| {
            let onde = distancia * 0.75;
            (Fagulha::Ponto, (x - y) * onde, (x + y) * onde)
        });
    raios.chain(pontos).collect()
}

fn pintar(area: Bounds<Pixels>, tempo: f32, raio: Cor, ponto: Cor, janela: &mut Window) {
    let meio = area.center() - point(px(celula::MOVIMENTO / 2.0), px(celula::MOVIMENTO / 2.0));
    for (fagulha, x, y) in fagulhas(tempo) {
        let passo = |celulas: f32| px(celulas.round() * celula::MOVIMENTO);
        let cor = match fagulha {
            Fagulha::Raio => raio,
            Fagulha::Ponto => ponto,
        };
        pintar_celula(meio + point(passo(x), passo(y)), cor, janela);
    }
}

impl Momento {
    pub fn fagulhas(self, raio: Cor, ponto: Cor) -> Option<impl IntoElement> {
        let marcha = self.marcha?;
        let desenho = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                pintar(area, marcha.tempo(agora(cx)), raio, ponto, janela);
            },
        );
        Some(suspender(
            desenho.size_full(),
            Posicao::EmVolta(FOLGA),
            Camada::Aviso,
        ))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_estrela_fica_cheia_na_quarta_batida() {
        let inicio = Instant::now();
        let mut brilho = Brilho {
            estado: Estado::Comum,
            marcha: None,
        };
        brilho.mudar(Estado::Ativo, inicio, false);
        let cheia = |batida| brilho.momento(inicio + tempo::BATIDA * batida).cheia;
        assert_eq!([0, 1, 2, 3].map(cheia), [false, false, false, true]);
    }

    #[test]
    fn desmarcar_nao_brilha() {
        let inicio = Instant::now();
        let mut brilho = Brilho {
            estado: Estado::Ativo,
            marcha: None,
        };
        brilho.mudar(Estado::Comum, inicio, false);
        assert_eq!(
            brilho.momento(inicio),
            Momento {
                cheia: false,
                marcha: None
            }
        );
    }

    #[test]
    fn quatro_raios_e_quatro_pontos_saltam_e_somem() {
        let conta = |tempo, qual| {
            fagulhas(tempo)
                .iter()
                .filter(|(fagulha, _, _)| *fagulha == qual)
                .count()
        };
        assert_eq!(
            (conta(0.2, Fagulha::Raio), conta(0.2, Fagulha::Ponto)),
            (8, 4)
        );
        assert!(conta(0.9, Fagulha::Raio) < 8);
        assert!(fagulhas(1.0).is_empty() && fagulhas(0.0).is_empty());
    }
}
