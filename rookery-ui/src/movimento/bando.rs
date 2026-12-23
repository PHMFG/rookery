use std::f32::consts::TAU;

pub(crate) const AVES: usize = 150;

const ANGULO_DE_OURO: f32 = 0.618_034;
const FOLEGO: f32 = 0.06;
const ATRASO: f32 = 0.09;

fn passo(volta: f32) -> f32 {
    TAU * (volta + FOLEGO * (2.0 * TAU * volta).sin())
}

fn centro(volta: f32) -> (f32, f32) {
    let angulo = passo(volta);
    (0.46 * angulo.sin(), 0.30 * (2.0 * angulo + 0.6).sin())
}

pub(crate) fn sorte(ave: usize) -> f32 {
    (ave as f32 * ANGULO_DE_OURO).fract()
}

pub(crate) fn ave(ave: usize, volta: f32, abertura: f32) -> (f32, f32) {
    let longe = ((ave as f32 + 0.5) / AVES as f32).sqrt();
    let (x, y) = centro(volta - ATRASO * longe * sorte(ave * 7 + 3));
    let angulo = passo(volta);
    let giro = TAU * ave as f32 * ANGULO_DE_OURO + angulo;
    let aperto = 0.30 + 0.08 * (2.0 * angulo).sin();
    let raio = longe * (aperto + abertura * 2.2);
    let achatado = 0.75 + 0.2 * (angulo + 1.0).cos();
    (
        x * (1.0 - abertura) + raio * giro.cos(),
        y * (1.0 - abertura) + raio * giro.sin() * achatado,
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    fn longe((ax, ay): (f32, f32), (bx, by): (f32, f32)) -> f32 {
        (ax - bx).hypot(ay - by)
    }

    #[test]
    fn a_volta_termina_onde_comecou() {
        for numero in 0..AVES {
            assert!(longe(ave(numero, 0.0, 0.0), ave(numero, 1.0, 0.0)) < 0.001);
        }
    }

    #[test]
    fn o_bando_voa_junto_e_dentro_do_cartao() {
        for parte in 0..84 {
            let volta = parte as f32 / 84.0;
            for numero in 0..AVES {
                let (x, y) = ave(numero, volta, 0.0);
                assert!(x.abs() < 0.95 && y.abs() < 0.95, "{numero} em {volta}");
            }
        }
    }

    #[test]
    fn acelera_e_desacelera_duas_vezes_sem_parar() {
        let velocidades: Vec<f32> = (0..84)
            .map(|parte| passo((parte + 1) as f32 / 84.0) - passo(parte as f32 / 84.0))
            .collect();
        assert!(velocidades.iter().all(|velocidade| *velocidade > 0.0));
        let picos = (0..84)
            .filter(|parte| {
                let em = |indice: usize| velocidades[indice % 84];
                em(*parte) > em(parte + 83) && em(*parte) >= em(parte + 1)
            })
            .count();
        assert_eq!(picos, 2);
    }

    #[test]
    fn no_fim_o_bando_se_abre() {
        let media = |abertura| {
            (0..AVES)
                .map(|numero| longe(ave(numero, 0.3, abertura), (0.0, 0.0)))
                .sum::<f32>()
                / AVES as f32
        };
        assert!(media(1.0) > 2.0 * media(0.0));
    }
}
