use std::ops::Range;

use gpui::{
    BorderStyle, Bounds, ContentMask, Pixels, Point, Window, fill, point, px, quad, size,
    transparent_black,
};
use rookery_tokens::{Cor, celula, frente};

use crate::aparencia::tinta;
use crate::movimento::contorno::{Contorno, Partida};
use crate::movimento::faixas::{Celula, Faixa, juntar_na_janela};
use crate::movimento::recorte::Recorte;

pub(crate) fn grade_de(area: Bounds<Pixels>) -> (usize, usize) {
    let quantas =
        |tamanho: Pixels| (f32::from(tamanho) / celula::MOVIMENTO).ceil().max(0.0) as usize;
    (quantas(area.size.width), quantas(area.size.height))
}

pub(crate) fn em_celulas(area: Bounds<Pixels>, ponto: Point<Pixels>) -> (f32, f32) {
    let dentro = ponto - area.origin;
    (
        f32::from(dentro.x) / celula::MOVIMENTO,
        f32::from(dentro.y) / celula::MOVIMENTO,
    )
}

fn lugar_da(faixa: Faixa, area: Bounds<Pixels>) -> Bounds<Pixels> {
    let lado = px(celula::MOVIMENTO);
    let origem = area.origin + point(lado * faixa.coluna as f32, lado * faixa.linha as f32);
    let tamanho = size(lado * faixa.colunas as f32, lado * faixa.linhas as f32);
    Bounds::new(origem, tamanho).intersect(&area)
}

fn faixa_visivel(
    area: Bounds<Pixels>,
    (colunas, linhas): (usize, usize),
    janela: &Window,
) -> (Range<usize>, Range<usize>) {
    let visivel = area.intersect(&janela.content_mask().bounds);
    if visivel.size.width <= px(0.0) || visivel.size.height <= px(0.0) {
        return (0..0, 0..0);
    }
    let inicio = |pos: Pixels, base: Pixels, limite: usize| {
        ((f32::from(pos - base) / celula::MOVIMENTO).floor().max(0.0) as usize).min(limite)
    };
    let fim = |pos: Pixels, base: Pixels, limite: usize| {
        ((f32::from(pos - base) / celula::MOVIMENTO).ceil().max(0.0) as usize).min(limite)
    };
    (
        inicio(visivel.left(), area.left(), colunas)..fim(visivel.right(), area.left(), colunas),
        inicio(visivel.top(), area.top(), linhas)..fim(visivel.bottom(), area.top(), linhas),
    )
}

pub(crate) fn recortar(
    area: Bounds<Pixels>,
    acesa: impl Fn(Celula) -> bool,
    janela: &mut Window,
    mut pintar: impl FnMut(&mut Window),
) {
    let (colunas, linhas) = faixa_visivel(area, grade_de(area), janela);
    for faixa in juntar_na_janela(colunas, linhas, acesa) {
        let mascara = ContentMask {
            bounds: lugar_da(faixa, area),
        };
        janela.with_content_mask(Some(mascara), &mut pintar);
    }
}

pub(crate) fn so_as_celulas(area: Bounds<Pixels>, acesa: impl Fn(Celula) -> bool) -> Recorte {
    let (colunas, linhas) = grade_de(area);
    let faixas = juntar_na_janela(0..colunas, 0..linhas, acesa);
    Recorte::em_partes(faixas.into_iter().map(|faixa| lugar_da(faixa, area)))
}

pub(crate) fn pintar_celulas(
    area: Bounds<Pixels>,
    raio: f32,
    cor: Cor,
    acesa: impl Fn(Celula) -> bool,
    janela: &mut Window,
) {
    let (colunas, linhas) = faixa_visivel(area, grade_de(area), janela);
    let cheia = fill(area, tinta(cor)).corner_radii(px(raio));
    for faixa in juntar_na_janela(colunas, linhas, acesa) {
        let lugar = lugar_da(faixa, area);
        if toca_o_canto(lugar, area, px(raio)) {
            let mascara = ContentMask { bounds: lugar };
            janela.with_content_mask(Some(mascara), |janela| janela.paint_quad(cheia.clone()));
        } else {
            janela.paint_quad(fill(lugar, tinta(cor)));
        }
    }
}

fn toca_o_canto(lugar: Bounds<Pixels>, area: Bounds<Pixels>, raio: Pixels) -> bool {
    let perto_na_largura = lugar.left() < area.left() + raio || lugar.right() > area.right() - raio;
    let perto_na_altura = lugar.top() < area.top() + raio || lugar.bottom() > area.bottom() - raio;
    perto_na_largura && perto_na_altura
}

pub(crate) fn pintar_liso(area: Bounds<Pixels>, raio: f32, cor: Cor, janela: &mut Window) {
    janela.paint_quad(fill(area, tinta(cor)).corner_radii(px(raio)));
}

pub(crate) fn pintar_celula(origem: Point<Pixels>, cor: Cor, janela: &mut Window) {
    let lado = px(celula::MOVIMENTO);
    janela.paint_quad(fill(Bounds::new(origem, size(lado, lado)), tinta(cor)));
}

pub(crate) struct Traco {
    pub raio: f32,
    pub espessura: f32,
    pub cor: Cor,
}

pub(crate) fn pintar_traco(area: Bounds<Pixels>, traco: &Traco, janela: &mut Window) {
    janela.paint_quad(quad(
        area,
        px(traco.raio),
        transparent_black(),
        px(traco.espessura),
        tinta(traco.cor),
        BorderStyle::Solid,
    ));
}

pub(crate) fn correr_traco(
    area: Bounds<Pixels>,
    traco: &Traco,
    partida: Partida,
    andado: f32,
    janela: &mut Window,
) {
    if andado >= 1.0 {
        return pintar_traco(area, traco, janela);
    }
    let contorno = Contorno {
        grade: grade_de(area),
        canto: (traco.raio / celula::MOVIMENTO).ceil() as usize,
        partida,
    };
    recortar(
        area,
        contorno.passou(frente::MEDIA, andado),
        janela,
        |janela| pintar_traco(area, traco, janela),
    );
}

#[cfg(test)]
mod testes {
    use super::*;

    fn area(largura: f32, altura: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(10.0), px(20.0)), size(px(largura), px(altura)))
    }

    #[test]
    fn a_grade_cobre_a_peca_inteira() {
        assert_eq!(grade_de(area(28.0, 28.0)), (7, 7));
        assert_eq!(grade_de(area(29.0, 1.0)), (8, 1));
        assert_eq!(grade_de(area(0.0, 0.0)), (0, 0));
    }

    #[test]
    fn a_ultima_celula_nao_sai_da_peca() {
        let faixa = Faixa {
            coluna: 6,
            linha: 0,
            colunas: 2,
            linhas: 1,
        };
        let lugar = lugar_da(faixa, area(29.0, 28.0));
        assert_eq!(lugar.right(), px(39.0));
    }

    #[test]
    fn so_o_canto_precisa_da_curva() {
        let peca = area(100.0, 40.0);
        let em = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(4.0), px(4.0)));
        assert!(toca_o_canto(em(10.0, 20.0), peca, px(8.0)));
        assert!(toca_o_canto(em(106.0, 56.0), peca, px(8.0)));
        assert!(!toca_o_canto(em(50.0, 20.0), peca, px(8.0)));
        assert!(!toca_o_canto(em(10.0, 40.0), peca, px(8.0)));
    }
}
