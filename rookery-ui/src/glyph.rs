use gpui::{Bounds, Pixels, Window, fill, point, size};
use rookery_tokens::Color;

use crate::appearance::tinta;

const LADO: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glifo {
    linhas: [u8; LADO],
}

impl Glifo {
    pub const TORRE: Self = Self::novo([0b10101, 0b11111, 0b01110, 0b01110, 0b11111]);

    pub const fn novo(linhas: [u8; LADO]) -> Self {
        Self { linhas }
    }

    pub(crate) fn cheias(self) -> impl Iterator<Item = (usize, usize)> {
        (0..LADO)
            .flat_map(|linha| (0..LADO).map(move |coluna| (coluna, linha)))
            .filter(move |(coluna, linha)| self.linhas[*linha] >> (LADO - 1 - coluna) & 1 == 1)
    }

    pub(crate) fn pintar(self, area: Bounds<Pixels>, cor: Color, janela: &mut Window) {
        let bloco = area.size.width / LADO as f32;
        for (coluna, linha) in self.cheias() {
            let origem = area.origin + point(bloco * coluna as f32, bloco * linha as f32);
            janela.paint_quad(fill(Bounds::new(origem, size(bloco, bloco)), tinta(cor)));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn bit_mais_alto_e_a_coluna_da_esquerda() {
        let glifo = Glifo::novo([0b10000, 0, 0, 0, 0b00001]);
        assert_eq!(glifo.cheias().collect::<Vec<_>>(), [(0, 0), (4, 4)]);
    }
}
