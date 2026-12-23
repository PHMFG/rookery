use std::time::Instant;

use gpui::{Bounds, Pixels, Point, Window, point, px};
use rookery_tokens::{Cor, celula, curva, tempo};

use crate::movimento::curva::{andado, trecho};
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::pintar_celula;

const CELULAS: usize = 60;
const ANGULO_DE_OURO: f32 = 0.618_034;
const TEMPO_NO_AR: f32 = 0.72;
const ARCO: f32 = 0.22;
const NINHO: f32 = 2.0;

#[derive(Clone, Debug)]
pub(crate) struct Voo {
    partida: Bounds<Pixels>,
    chegada: Point<Pixels>,
    cores: [Cor; 3],
    marcha: Marcha,
}

fn sorte(numero: usize) -> f32 {
    (numero as f32 * ANGULO_DE_OURO).fract()
}

impl Voo {
    pub fn novo(
        partida: Bounds<Pixels>,
        chegada: Point<Pixels>,
        cores: [Cor; 3],
        agora: Instant,
    ) -> Self {
        Self {
            partida,
            chegada,
            cores,
            marcha: Marcha::nova(tempo::TRAVESSIA, agora),
        }
    }

    pub fn proxima(&self, agora: Instant) -> Option<Instant> {
        self.marcha.proxima(agora)
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        self.marcha.acabou(agora)
    }

    fn lugar(&self, numero: usize, tempo: f32) -> Option<Point<f32>> {
        let saida = (1.0 - TEMPO_NO_AR) * numero as f32 / CELULAS as f32;
        let parte = trecho(tempo, saida, saida + TEMPO_NO_AR);
        if parte >= 1.0 {
            return None;
        }
        let andado = andado(curva::S, parte);
        let medida = |tamanho: Pixels| f32::from(tamanho);
        let (x0, y0) = (
            medida(self.partida.left()) + medida(self.partida.size.width) * sorte(numero * 3 + 1),
            medida(self.partida.top()) + medida(self.partida.size.height) * sorte(numero * 5 + 2),
        );
        let espalha = |numero| (sorte(numero) - 0.5) * 2.0 * NINHO * celula::MOVIMENTO;
        let (x1, y1) = (
            medida(self.chegada.x) + espalha(numero * 7 + 3),
            medida(self.chegada.y) + espalha(numero * 11 + 4),
        );
        let distancia = (x1 - x0).hypot(y1 - y0);
        let altura = ARCO * distancia * (0.6 + 0.8 * sorte(numero * 13 + 5));
        let subida = altura * 4.0 * andado * (1.0 - andado);
        Some(Point {
            x: x0 + (x1 - x0) * andado,
            y: y0 + (y1 - y0) * andado - subida,
        })
    }

    pub fn pintar(&self, agora: Instant, janela: &mut Window) {
        let tempo = self.marcha.tempo(agora);
        for numero in 0..CELULAS {
            let Some(lugar) = self.lugar(numero, tempo) else {
                continue;
            };
            let na_grade = |lado: f32| px((lado / celula::MOVIMENTO).round() * celula::MOVIMENTO);
            let cor = self.cores[numero % self.cores.len()];
            pintar_celula(point(na_grade(lugar.x), na_grade(lugar.y)), cor, janela);
        }
    }
}

#[cfg(test)]
mod testes {
    use gpui::size;
    use rookery_tokens::neutro;

    use super::*;

    fn voo(agora: Instant) -> Voo {
        let partida = Bounds::new(point(px(400.0), px(200.0)), size(px(160.0), px(120.0)));
        Voo::novo(
            partida,
            point(px(20.0), px(300.0)),
            [neutro::N300, neutro::N500, neutro::N700],
            agora,
        )
    }

    #[test]
    fn todas_saem_do_cartao_e_pousam_perto_da_pasta() {
        let voo = voo(Instant::now());
        for numero in 0..CELULAS {
            let saida = voo.lugar(numero, 0.0).expect("ainda não chegou");
            let ponto = point(px(saida.x), px(saida.y));
            assert!(voo.partida.contains(&ponto), "{numero}");
            assert!(voo.lugar(numero, 1.0).is_none());
        }
    }

    #[test]
    fn o_caminho_e_um_arco_por_cima_da_reta() {
        let voo = voo(Instant::now());
        let meio = voo.lugar(0, TEMPO_NO_AR * 0.45).expect("está no ar");
        assert!(meio.y < 200.0);
    }

    #[test]
    fn levantam_devagar_e_cruzam_rapido() {
        let voo = voo(Instant::now());
        let em = |tempo| voo.lugar(0, tempo).map_or(0.0, |lugar| lugar.x);
        let (comeco, meio) = (em(0.0) - em(0.05), em(0.30) - em(0.35));
        assert!(meio > 3.0 * comeco);
    }
}
