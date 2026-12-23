use crate::movimento::faixas::Celula;
use crate::movimento::frente::Frente;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Partida {
    CantoDeCima,
    LadoEsquerdo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Contorno {
    pub grade: (usize, usize),
    pub canto: usize,
    pub partida: Partida,
}

impl Contorno {
    fn no_traco(&self, celula: Celula) -> bool {
        let borda = |posicao: usize, total: usize| posicao.min(total - 1 - posicao);
        let (x, y) = (
            borda(celula.coluna, self.grade.0),
            borda(celula.linha, self.grade.1),
        );
        x == 0 || y == 0 || (x < self.canto && y < self.canto)
    }

    fn volta(&self) -> f32 {
        2.0 * (self.grade.0 + self.grade.1) as f32
    }

    fn posicao(&self, celula: Celula) -> f32 {
        let (largura, altura) = (self.grade.0 as f32, self.grade.1 as f32);
        let (x, y) = (celula.coluna as f32 + 0.5, celula.linha as f32 + 0.5);
        let bordas = [
            (y, x),
            (largura - x, largura + y),
            (altura - y, 2.0 * largura + altura - x),
            (x, 2.0 * (largura + altura) - y),
        ];
        bordas
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, posicao)| posicao)
    }

    fn distancia(&self, celula: Celula) -> f32 {
        match self.partida {
            Partida::LadoEsquerdo => celula.coluna as f32,
            Partida::CantoDeCima => {
                let posicao = self.posicao(celula);
                posicao.min(self.volta() - posicao)
            }
        }
    }

    fn maior(&self) -> f32 {
        match self.partida {
            Partida::LadoEsquerdo => self.grade.0.saturating_sub(1) as f32,
            Partida::CantoDeCima => self.volta() / 2.0,
        }
    }

    pub fn passou(self, largura: f32, andado: f32) -> impl Fn(Celula) -> bool + Copy {
        let frente = Frente::nova(self.maior(), largura);
        move |celula| self.no_traco(celula) && frente.passou(self.distancia(celula), celula, andado)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn acesas(partida: Partida, andado: f32) -> Vec<Celula> {
        let contorno = Contorno {
            grade: (30, 20),
            canto: 3,
            partida,
        };
        let passou = contorno.passou(8.0, andado);
        (0..20)
            .flat_map(|linha| (0..30).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| passou(*celula))
            .collect()
    }

    #[test]
    fn no_fim_a_volta_inteira_esta_acesa_e_o_meio_nao() {
        for partida in [Partida::CantoDeCima, Partida::LadoEsquerdo] {
            let volta = acesas(partida, 1.0);
            assert_eq!(volta.len(), 2 * (30 + 20) - 4 + 4 * 4);
            assert!(
                volta
                    .iter()
                    .all(|celula| celula.coluna != 10 || celula.linha == 0 || celula.linha == 19)
            );
        }
    }

    #[test]
    fn do_canto_as_duas_pontas_andam_juntas_e_se_encontram_no_oposto() {
        let meio = acesas(Partida::CantoDeCima, 0.5);
        let tem = |coluna, linha| meio.contains(&Celula { coluna, linha });
        assert!(tem(0, 0) && tem(10, 0) && tem(0, 10));
        assert!(!tem(29, 19) && !tem(29, 10));
    }

    #[test]
    fn do_lado_os_dois_tracos_correm_para_a_direita() {
        let meio = acesas(Partida::LadoEsquerdo, 0.5);
        let tem = |coluna, linha| meio.contains(&Celula { coluna, linha });
        assert!(tem(0, 10) && tem(8, 0) && tem(8, 19));
        assert!(!tem(29, 0) && !tem(29, 19));
    }
}
