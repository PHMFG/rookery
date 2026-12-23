use std::time::Instant;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Styled, Window, canvas, relative,
};
use rookery_tokens::{Cor, Modo, curva, raio, tempo};

use crate::aparencia::ComTema;
use crate::movimento::compasso::{agora, na_batida, nascimento};
use crate::movimento::faixas::Celula;
use crate::movimento::frente::bayer;
use crate::movimento::marcha::{Marcha, batidas};
use crate::movimento::pintura::{grade_de, pintar_celulas};

const FAIXAS: usize = 4;
const ALTURA: f32 = 0.42;
const DEGRAUS: f32 = 4.5;
const LISO: f32 = 0.35;
const BATIDAS_ENTRE_FAIXAS: u32 = 10;

fn marcha_da_faixa(indice: usize, nasceu: Instant) -> Marcha {
    let espera = BATIDAS_ENTRE_FAIXAS * indice as u32;
    let duracao = batidas(tempo::MARCA) - BATIDAS_ENTRE_FAIXAS * (FAIXAS as u32 - 1);
    Marcha::de_batidas(duracao, nasceu + tempo::BATIDA * espera)
}

fn na_faixa(indice: usize, altura: f32, celula: Celula, subida: f32) -> bool {
    let faltando = (1.0 - subida) * (DEGRAUS + 1.0);
    let andado = altura * DEGRAUS - faltando - indice as f32;
    ((andado - LISO) / (1.0 - LISO)) > bayer(celula.coluna, celula.linha)
}

#[derive(IntoElement)]
pub struct Arco {
    id: ElementId,
    faixas: [Cor; FAIXAS],
}

impl Arco {
    pub fn novo(id: impl Into<ElementId>, faixas: [Cor; FAIXAS]) -> Self {
        Self {
            id: id.into(),
            faixas,
        }
    }
}

fn pintar(
    area: Bounds<Pixels>,
    faixas: [Cor; FAIXAS],
    subidas: [f32; FAIXAS],
    janela: &mut Window,
) {
    let linhas = grade_de(area).1.max(1) as f32;
    let nela = |indice: usize, celula: Celula| {
        let altura = (celula.linha as f32 + 0.5) / linhas;
        na_faixa(indice, altura, celula, subidas[indice])
    };
    for (indice, cor) in faixas.into_iter().enumerate() {
        let acesa =
            |celula| nela(indice, celula) && !(indice + 1..FAIXAS).any(|acima| nela(acima, celula));
        pintar_celulas(area, raio::JANELA, cor, acesa, janela);
    }
}

impl RenderOnce for Arco {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let nasceu = nascimento(self.id, janela, cx);
        let (faixas, claro) = (self.faixas, cx.tema().modo == Modo::Claro);
        canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                if !claro {
                    return;
                }
                let agora = agora(cx);
                let marchas = std::array::from_fn(|indice| {
                    nasceu.map(|nasceu| marcha_da_faixa(indice, nasceu))
                });
                let subidas = marchas.map(|marcha: Option<Marcha>| {
                    marcha.map_or(1.0, |marcha| marcha.andado(curva::FREADA, agora))
                });
                pintar(area, faixas, subidas, janela);
                let proxima = marchas
                    .into_iter()
                    .flatten()
                    .filter_map(|marcha| marcha.proxima(agora))
                    .min();
                na_batida(proxima, janela, cx);
            },
        )
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(relative(ALTURA))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn faixa_em(altura: f32, subida: f32) -> usize {
        let celula = Celula {
            coluna: 3,
            linha: 5,
        };
        (0..FAIXAS)
            .filter(|indice| na_faixa(*indice, altura, celula, subida))
            .count()
    }

    #[test]
    fn as_quatro_faixas_ficam_uma_abaixo_da_outra() {
        assert_eq!(faixa_em(0.02, 1.0), 0);
        assert_eq!(faixa_em(0.24, 1.0), 1);
        assert_eq!(faixa_em(0.46, 1.0), 2);
        assert_eq!(faixa_em(0.68, 1.0), 3);
        assert_eq!(faixa_em(0.95, 1.0), 4);
    }

    #[test]
    fn no_comeco_nada_aparece_e_as_faixas_saem_uma_por_vez() {
        assert_eq!(faixa_em(1.0, 0.0), 0);
        let nasceu = Instant::now();
        let meio = nasceu + tempo::BATIDA * 12;
        let andadas: Vec<u32> = (0..FAIXAS)
            .map(|indice| marcha_da_faixa(indice, nasceu).batida(meio))
            .collect();
        assert_eq!(andadas, [13, 3, 0, 0]);
        let fim = nasceu + tempo::MARCA;
        assert!((0..FAIXAS).all(|indice| marcha_da_faixa(indice, nasceu).acabou(fim)));
    }
}
