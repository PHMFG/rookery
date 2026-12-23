use gpui::{Bounds, Pixels, Window, point, px};
use rookery_tokens::{Cor, celula, curva, frente, tempo};

use crate::movimento::curva::andado;
use crate::movimento::faixas::Celula;
use crate::movimento::frente::{Lado, Origem, bayer};
use crate::movimento::marcha::batidas;
use crate::movimento::pintura::{grade_de, pintar_celula};

const CAI_UMA_EM_CADA: usize = 3;
const GRAVIDADE: f32 = 0.35;
const MAIOR_QUEDA: f32 = 14.0;

pub(crate) struct Desfiado {
    grade: (usize, usize),
    batida: u32,
    caminho: Vec<f32>,
}

impl Desfiado {
    pub fn novo(area: Bounds<Pixels>, batida: u32) -> Self {
        let total = batidas(tempo::CONTEUDO);
        Self {
            grade: grade_de(area),
            batida: batida.min(total),
            caminho: (0..=total)
                .map(|batida| andado(curva::ARRANCADA, batida as f32 / total as f32))
                .collect(),
        }
    }

    fn ordem(&self, celula: Celula) -> f32 {
        let origem = Origem::Lado(Lado::Baixo);
        let distancia = origem.distancia(celula, self.grade);
        (distancia + frente::PEQUENA * bayer(celula.coluna, celula.linha))
            / (origem.maior(self.grade) + frente::PEQUENA)
    }

    pub fn resta(&self, celula: Celula) -> bool {
        self.ordem(celula) >= self.caminho[self.batida as usize]
    }

    fn queda(&self, celula: Celula) -> Option<f32> {
        if !(celula.coluna * 2 + celula.linha).is_multiple_of(CAI_UMA_EM_CADA) {
            return None;
        }
        let ordem = self.ordem(celula);
        let soltou = self.caminho.partition_point(|andado| *andado <= ordem);
        let caindo = (self.batida as usize).checked_sub(soltou)? as f32;
        let distancia = (GRAVIDADE * caindo * caindo).round();
        (distancia <= MAIOR_QUEDA).then_some(distancia)
    }

    pub fn pintar_queda(&self, area: Bounds<Pixels>, cor: Cor, janela: &mut Window) {
        let lado = px(celula::MOVIMENTO);
        for linha in 0..self.grade.1 {
            for coluna in 0..self.grade.0 {
                let celula = Celula { coluna, linha };
                if let Some(queda) = self.queda(celula) {
                    let lugar = point(lado * coluna as f32, lado * (linha as f32 + queda));
                    pintar_celula(area.origin + lugar, cor, janela);
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use gpui::size;

    use super::*;

    fn desfiado(batida: u32) -> Desfiado {
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(120.0), px(80.0)));
        Desfiado::novo(area, batida)
    }

    fn restam(batida: u32) -> usize {
        let desfiado = desfiado(batida);
        (0..20)
            .flat_map(|linha| (0..30).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| desfiado.resta(*celula))
            .count()
    }

    #[test]
    fn some_devagar_no_comeco_e_de_uma_vez_no_fim() {
        assert_eq!((restam(0), restam(25)), (600, 0));
        assert!(restam(12) > 480, "{}", restam(12));
        assert!(restam(22) > 120, "{}", restam(22));
    }

    #[test]
    fn a_de_baixo_solta_antes_da_de_cima() {
        let meio = desfiado(18);
        let em = |linha| meio.resta(Celula { coluna: 3, linha });
        assert!(em(0) && !em(19));
    }

    #[test]
    fn uma_em_cada_tres_cai_ganhando_velocidade() {
        let solta = Celula {
            coluna: 0,
            linha: 18,
        };
        let quedas: Vec<f32> = (0..=25)
            .filter_map(|batida| desfiado(batida).queda(solta))
            .collect();
        assert!(quedas.is_sorted() && quedas.len() > 3);
        assert!(quedas.windows(3).any(|q| q[2] - q[1] > q[1] - q[0]));
        let presa = Celula {
            coluna: 1,
            linha: 18,
        };
        assert_eq!(desfiado(24).queda(presa), None);
    }
}
