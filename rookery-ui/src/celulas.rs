use gpui::{Bounds, Pixels, Window, fill, point, px, size};
use rookery_tokens::{Cor, celula};

use crate::aparencia::tinta;

const LADO: usize = 8;

const BAYER: [[u8; LADO]; LADO] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

pub(crate) fn bayer(coluna: usize, linha: usize) -> f32 {
    (f32::from(BAYER[linha % LADO][coluna % LADO]) + 0.5) / 64.0
}

pub(crate) fn pintar_fileira(
    area: Bounds<Pixels>,
    linha: usize,
    colunas: usize,
    cor: Cor,
    cheia: impl Fn(usize) -> bool,
    janela: &mut Window,
) {
    let lado = px(celula::MOVIMENTO);
    let mut inicio = None;
    for coluna in 0..=colunas {
        let acesa = coluna < colunas && cheia(coluna);
        match (acesa, inicio) {
            (true, None) => inicio = Some(coluna),
            (false, Some(primeira)) => {
                let origem = area.origin + point(lado * primeira as f32, lado * linha as f32);
                let trecho = size(lado * (coluna - primeira) as f32, lado);
                janela.paint_quad(fill(Bounds::new(origem, trecho), tinta(cor)));
                inicio = None;
            }
            (true, Some(_)) | (false, None) => {}
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn matriz_tem_cada_ordem_uma_vez_so() {
        let mut ordens: Vec<u8> = BAYER.into_iter().flatten().collect();
        ordens.sort_unstable();
        assert_eq!(ordens, (0..64).collect::<Vec<u8>>());
    }
}
