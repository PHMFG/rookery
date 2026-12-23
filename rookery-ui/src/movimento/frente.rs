use crate::movimento::faixas::Celula;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lado {
    Esquerda,
    Direita,
    Cima,
    Baixo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Origem {
    Lado(Lado),
    Canto,
    Ponto { coluna: f32, linha: f32 },
}

impl Origem {
    pub fn distancia(self, celula: Celula, grade: (usize, usize)) -> f32 {
        let (coluna, linha) = (celula.coluna as f32, celula.linha as f32);
        let ultima = |total: usize| total.saturating_sub(1) as f32;
        match self {
            Self::Lado(Lado::Esquerda) => coluna,
            Self::Lado(Lado::Direita) => ultima(grade.0) - coluna,
            Self::Lado(Lado::Cima) => linha,
            Self::Lado(Lado::Baixo) => ultima(grade.1) - linha,
            Self::Canto => coluna + linha,
            Self::Ponto {
                coluna: x,
                linha: y,
            } => (coluna + 0.5 - x).hypot(linha + 0.5 - y),
        }
    }

    pub fn maior(self, grade: (usize, usize)) -> f32 {
        let pontas = [
            (0, 0),
            (grade.0.saturating_sub(1), 0),
            (0, grade.1.saturating_sub(1)),
            (grade.0.saturating_sub(1), grade.1.saturating_sub(1)),
        ];
        pontas
            .into_iter()
            .map(|(coluna, linha)| self.distancia(Celula { coluna, linha }, grade))
            .fold(0.0, f32::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frente {
    maior: f32,
    largura: f32,
}

impl Frente {
    pub fn nova(maior: f32, largura: f32) -> Self {
        Self { maior, largura }
    }

    pub fn passou(&self, distancia: f32, celula: Celula, andado: f32) -> bool {
        let ordem = distancia + self.largura * bayer(celula.coluna, celula.linha);
        ordem < andado * (self.maior + self.largura)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Avanco {
    pub origem: Origem,
    pub largura: f32,
    pub andado: f32,
}

impl Avanco {
    pub fn do_lado(lado: Lado, largura: f32, andado: f32) -> Self {
        Self {
            origem: Origem::Lado(lado),
            largura,
            andado,
        }
    }

    pub fn do_ponto((coluna, linha): (f32, f32), largura: f32, andado: f32) -> Self {
        Self {
            origem: Origem::Ponto { coluna, linha },
            largura,
            andado,
        }
    }

    pub fn na(self, grade: (usize, usize)) -> impl Fn(Celula) -> bool + Copy {
        let frente = Frente::nova(self.origem.maior(grade), self.largura);
        move |celula| frente.passou(self.origem.distancia(celula, grade), celula, self.andado)
    }
}

pub(crate) fn na_faixa(distancia: f32, celula: Celula, meia_largura: f32) -> bool {
    bayer(celula.coluna, celula.linha) < 1.0 - distancia.abs() / meia_largura
}

pub(crate) fn no_anel(distancia: f32, celula: Celula, raio: f32, largura: f32) -> bool {
    let dentro = (raio - distancia) / largura;
    let densidade = 1.6 * (1.0 - (2.0 * dentro - 1.0).abs());
    bayer(celula.coluna, celula.linha) < densidade
}

#[cfg(test)]
mod testes {
    use super::*;

    const GRADE: (usize, usize) = (40, 7);

    fn passadas(avanco: Avanco) -> Vec<Celula> {
        let passou = avanco.na(GRADE);
        (0..GRADE.1)
            .flat_map(|linha| (0..GRADE.0).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| passou(*celula))
            .collect()
    }

    #[test]
    fn matriz_tem_cada_ordem_uma_vez_so() {
        let mut ordens: Vec<u8> = BAYER.into_iter().flatten().collect();
        ordens.sort_unstable();
        assert_eq!(ordens, (0..64).collect::<Vec<u8>>());
    }

    #[test]
    fn comeca_sem_nenhuma_celula_e_termina_com_todas() {
        for origem in [
            Origem::Lado(Lado::Esquerda),
            Origem::Lado(Lado::Direita),
            Origem::Lado(Lado::Cima),
            Origem::Lado(Lado::Baixo),
            Origem::Canto,
            Origem::Ponto {
                coluna: 3.0,
                linha: 2.0,
            },
        ] {
            let em = |andado| Avanco {
                origem,
                largura: 8.0,
                andado,
            };
            assert!(passadas(em(0.0)).is_empty(), "{origem:?}");
            assert_eq!(passadas(em(1.0)).len(), 280, "{origem:?}");
        }
    }

    #[test]
    fn so_a_faixa_da_frente_se_mistura() {
        let passou = Avanco::do_lado(Lado::Esquerda, 8.0, 0.5).na(GRADE);
        let em = |coluna| {
            (0..GRADE.1)
                .filter(|linha| {
                    passou(Celula {
                        coluna,
                        linha: *linha,
                    })
                })
                .count()
        };
        let mistas = (0..GRADE.0).filter(|coluna| !matches!(em(*coluna), 0 | 7));
        assert!(mistas.count() <= 8);
        assert_eq!((em(0), em(39)), (7, 0));
    }

    #[test]
    fn celula_acesa_nao_apaga_enquanto_a_frente_avanca() {
        let mut antes = Vec::new();
        for parte in 0..=20 {
            let agora = passadas(Avanco::do_ponto((20.0, 3.5), 8.0, parte as f32 / 20.0));
            assert!(antes.iter().all(|celula| agora.contains(celula)));
            antes = agora;
        }
    }

    #[test]
    fn anel_tem_quatro_celulas_e_miolo_vazio() {
        let celula = Celula {
            coluna: 0,
            linha: 0,
        };
        assert!(no_anel(8.0, celula, 10.0, 4.0));
        assert!(!no_anel(5.0, celula, 10.0, 4.0));
        assert!(!no_anel(11.0, celula, 10.0, 4.0));
    }
}
