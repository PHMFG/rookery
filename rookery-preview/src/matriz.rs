#[derive(Clone, Copy)]
pub(crate) struct Matriz([[f32; 4]; 3]);

impl Matriz {
    pub const IDENTIDADE: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]);

    pub fn em_colunas(valores: &[f32]) -> Self {
        Self([0, 1, 2].map(|linha| {
            [0, 1, 2, 3].map(|coluna| valores.get(coluna * 4 + linha).copied().unwrap_or(0.0))
        }))
    }

    pub fn montar(lugar: &[f32], giro: &[f32], escala: &[f32]) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|parte| giro.get(parte).copied().unwrap_or(0.0));
        let giro = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let valor = |lista: &[f32], parte: usize| lista.get(parte).copied().unwrap_or(0.0);
        Self([0, 1, 2].map(|linha| {
            let [a, b, c] = [0, 1, 2].map(|coluna| giro[linha][coluna] * valor(escala, coluna));
            [a, b, c, valor(lugar, linha)]
        }))
    }

    pub fn camera(volta: f32, inclinacao: f32) -> Self {
        let (seno, cosseno) = volta.sin_cos();
        let de_lado = Self([
            [cosseno, 0.0, seno, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-seno, 0.0, cosseno, 0.0],
        ]);
        let (seno, cosseno) = inclinacao.sin_cos();
        let de_cima = Self([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, cosseno, -seno, 0.0],
            [0.0, seno, cosseno, 0.0],
        ]);
        de_cima.vezes(de_lado)
    }

    pub fn vezes(self, outra: Self) -> Self {
        Self(self.0.map(|linha| {
            let [mut a, mut b, mut c, mut d] = [0.0, 0.0, 0.0, linha[3]];
            for (peso, de_dentro) in linha.iter().zip(outra.0) {
                a += peso * de_dentro[0];
                b += peso * de_dentro[1];
                c += peso * de_dentro[2];
                d += peso * de_dentro[3];
            }
            [a, b, c, d]
        }))
    }

    pub fn ponto(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        self.0.map(|[a, b, c, d]| a * x + b * y + c * z + d)
    }

    pub fn direcao(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [p, q, r] = self.0.map(|[a, b, c, _]| [a, b, c]);
        let cofatores = [produto(q, r), produto(r, p), produto(p, q)];
        cofatores.map(|[a, b, c]| a * x + b * y + c * z)
    }
}

pub(crate) fn produto([a, b, c]: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}

pub(crate) fn unitario(vetor: [f32; 3]) -> Option<[f32; 3]> {
    let tamanho = vetor.iter().map(|valor| valor * valor).sum::<f32>().sqrt();
    (tamanho.is_finite() && tamanho > 0.0).then(|| vetor.map(|valor| valor / tamanho))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perto(um: [f32; 3], outro: [f32; 3]) -> bool {
        um.iter().zip(outro).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn mover_girar_e_esticar_acontecem_na_ordem_do_formato() {
        let meio = std::f32::consts::FRAC_1_SQRT_2;
        let lugar = Matriz::montar(&[1.0, 2.0, 3.0], &[0.0, 0.0, meio, meio], &[2.0, 1.0, 1.0]);
        assert!(perto(lugar.ponto([1.0, 0.0, 0.0]), [1.0, 4.0, 3.0]));
    }

    #[test]
    fn de_cima_para_baixo_soma_os_lugares() {
        let cima = Matriz::montar(&[1.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0], &[2.0; 3]);
        let baixo = Matriz::montar(&[0.0, 1.0, 0.0], &[0.0, 0.0, 0.0, 1.0], &[1.0; 3]);
        assert!(perto(cima.vezes(baixo).ponto([0.0; 3]), [1.0, 2.0, 0.0]));
    }

    #[test]
    fn direcao_continua_perpendicular_quando_a_peca_estica() {
        let esticada = Matriz::montar(&[0.0; 3], &[0.0, 0.0, 0.0, 1.0], &[4.0, 1.0, 1.0]);
        let normal = unitario(esticada.direcao([1.0, 1.0, 0.0])).unwrap();
        let borda = esticada.ponto([1.0, -1.0, 0.0]);
        let soma: f32 = normal.iter().zip(borda).map(|(a, b)| a * b).sum();
        assert!(soma.abs() < 1e-5);
    }
}
