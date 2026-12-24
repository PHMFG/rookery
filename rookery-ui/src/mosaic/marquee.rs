use gpui::{Bounds, Pixels, Point, point, px};
use rookery_tokens::espaco;

use super::arrangement::MARGEM;
use crate::selection::Selecao;
use crate::tile_layout::Disposicao;

const PASSO_DA_BORDA: f32 = 0.25;
const MAIOR_PASSO: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct NoConteudo {
    x: f32,
    y: f64,
}

pub(super) struct Laco {
    ancora: NoConteudo,
    pub ponto: Point<Pixels>,
    antes: Selecao,
}

fn no_conteudo(ponto: Point<Pixels>, canto: Point<Pixels>, rolagem: f64) -> NoConteudo {
    let dentro = ponto - canto;
    NoConteudo {
        x: f32::from(dentro.x),
        y: f64::from(f32::from(dentro.y)) + rolagem,
    }
}

impl Laco {
    pub fn novo(ponto: Point<Pixels>, canto: Point<Pixels>, rolagem: f64, antes: Selecao) -> Self {
        Self {
            ancora: no_conteudo(ponto, canto, rolagem),
            ponto,
            antes,
        }
    }

    pub fn moldura(&self, canto: Point<Pixels>, rolagem: f64) -> Bounds<Pixels> {
        let ancora = canto + point(px(self.ancora.x), px((self.ancora.y - rolagem) as f32));
        let menor = |a: Pixels, b: Pixels| a.min(b);
        let maior = |a: Pixels, b: Pixels| a.max(b);
        Bounds::from_corners(
            point(menor(ancora.x, self.ponto.x), menor(ancora.y, self.ponto.y)),
            point(maior(ancora.x, self.ponto.x), maior(ancora.y, self.ponto.y)),
        )
    }

    pub fn escolhidos(
        &self,
        disposicao: &Disposicao,
        canto: Point<Pixels>,
        rolagem: f64,
    ) -> Selecao {
        let ate = no_conteudo(self.ponto, canto, rolagem);
        let (x0, x1) = (self.ancora.x.min(ate.x), self.ancora.x.max(ate.x));
        let (y0, y1) = (self.ancora.y.min(ate.y), self.ancora.y.max(ate.y));
        let mut escolhidos = self.antes.clone();
        for lugar in disposicao.na_faixa(y0 - MARGEM..y1 - MARGEM) {
            let esquerda = lugar.x + espaco::E12;
            if esquerda < x1 && esquerda + lugar.largura > x0 {
                escolhidos.juntar(lugar.indice..lugar.indice + 1);
            }
        }
        escolhidos
    }

    pub fn passo_na_borda(&self, area: Bounds<Pixels>) -> f64 {
        let fora = if self.ponto.y < area.top() {
            self.ponto.y - area.top()
        } else {
            (self.ponto.y - area.bottom()).max(px(0.0))
        };
        f64::from((f32::from(fora) * PASSO_DA_BORDA).clamp(-MAIOR_PASSO, MAIOR_PASSO))
    }
}

#[cfg(test)]
mod testes {
    use gpui::size;

    use super::*;

    fn quadrados() -> Disposicao {
        Disposicao::calcular((0..9).map(|_| 1.0), 324.0, 100.0, 12.0)
    }

    fn escolhidos(de: (f32, f32), ate: (f32, f32), rolagem: f64) -> Vec<usize> {
        let canto = Point::default();
        let ponto = |(x, y): (f32, f32)| point(px(x), px(y));
        let mut laco = Laco::novo(ponto(de), canto, 0.0, Selecao::nenhuma());
        laco.ponto = ponto(ate);
        laco.escolhidos(&quadrados(), canto, rolagem)
            .indices()
            .collect()
    }

    #[test]
    fn pega_todo_item_que_encosta_no_retangulo() {
        assert_eq!(escolhidos((4.0, 4.0), (130.0, 60.0), 0.0), [0, 1]);
        assert_eq!(escolhidos((130.0, 130.0), (4.0, 4.0), 0.0), [0, 1, 3, 4]);
        assert!(escolhidos((2.0, 2.0), (8.0, 300.0), 0.0).is_empty());
    }

    #[test]
    fn rolar_com_o_botao_apertado_estica_o_retangulo() {
        assert_eq!(escolhidos((4.0, 4.0), (60.0, 60.0), 0.0), [0]);
        assert_eq!(escolhidos((4.0, 4.0), (60.0, 60.0), 200.0), [0, 3, 6]);
    }

    #[test]
    fn passar_da_borda_rola_mais_depressa_quanto_mais_longe() {
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(300.0), px(200.0)));
        let passo = |y: f32| {
            let mut laco = Laco::novo(Point::default(), Point::default(), 0.0, Selecao::nenhuma());
            laco.ponto = point(px(10.0), px(y));
            laco.passo_na_borda(area)
        };
        assert_eq!(passo(100.0), 0.0);
        assert!(passo(260.0) > passo(220.0) && passo(-40.0) < 0.0);
        assert_eq!(passo(9999.0), 24.0);
    }
}
