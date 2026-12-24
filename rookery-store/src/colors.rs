use image::DynamicImage;

const MAIS_CORES: usize = 5;
const OPACO: u8 = 128;
const DEGRAUS: usize = 16;
const MESMA_COR: i64 = 100 * 100;
const PARTE_MINIMA: u16 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tom {
    pub cor: [u8; 3],
    pub parte: u16,
}

#[derive(Clone, Copy, Default)]
struct Balde {
    soma: [u64; 3],
    pontos: u64,
}

impl Balde {
    fn cor(self) -> [u8; 3] {
        self.soma.map(|canal| (canal / self.pontos.max(1)) as u8)
    }
}

pub(crate) fn principais(imagem: &DynamicImage) -> Vec<Tom> {
    let imagem = imagem.to_rgba8();
    let mut baldes = vec![Balde::default(); DEGRAUS.pow(3)];
    let mut total = 0;
    for ponto in imagem.pixels() {
        let [vermelho, verde, azul, opacidade] = ponto.0;
        if opacidade < OPACO {
            continue;
        }
        let posicao = [vermelho, verde, azul].iter().fold(0, |posicao, canal| {
            posicao * DEGRAUS + usize::from(*canal) * DEGRAUS / 256
        });
        let balde = &mut baldes[posicao];
        for (soma, canal) in balde.soma.iter_mut().zip([vermelho, verde, azul]) {
            *soma += u64::from(canal);
        }
        balde.pontos += 1;
        total += 1;
    }
    juntar_parecidas(baldes, total)
}

fn juntar_parecidas(mut baldes: Vec<Balde>, total: u64) -> Vec<Tom> {
    baldes.retain(|balde| balde.pontos > 0);
    baldes.sort_by_key(|balde| std::cmp::Reverse(balde.pontos));
    let mut escolhidas: Vec<([u8; 3], u64)> = Vec::with_capacity(MAIS_CORES);
    for balde in baldes {
        let cor = balde.cor();
        let parecida = escolhidas
            .iter()
            .position(|(outra, _)| distancia(perceptual(cor), perceptual(*outra)) < MESMA_COR);
        match parecida {
            Some(posicao) => escolhidas[posicao].1 += balde.pontos,
            None if escolhidas.len() < MAIS_CORES => escolhidas.push((cor, balde.pontos)),
            None => {}
        }
    }
    escolhidas.sort_by_key(|(_, pontos)| std::cmp::Reverse(*pontos));
    escolhidas
        .into_iter()
        .map(|(cor, pontos)| Tom {
            cor,
            parte: (pontos * 1000 / total.max(1)) as u16,
        })
        .filter(|tom| tom.parte >= PARTE_MINIMA)
        .collect()
}

fn distancia(uma: [i32; 3], outra: [i32; 3]) -> i64 {
    uma.iter()
        .zip(outra)
        .map(|(a, b)| i64::from(a - b).pow(2))
        .sum()
}

pub(crate) fn perceptual(cor: [u8; 3]) -> [i32; 3] {
    let [vermelho, verde, azul] = cor.map(|canal| {
        let canal = f32::from(canal) / 255.0;
        if canal <= 0.040_45 {
            canal / 12.92
        } else {
            ((canal + 0.055) / 1.055).powf(2.4)
        }
    });
    let longo = (0.412_221_46 * vermelho + 0.536_332_55 * verde + 0.051_445_995 * azul).cbrt();
    let medio = (0.211_903_5 * vermelho + 0.680_699_5 * verde + 0.107_396_96 * azul).cbrt();
    let curto = (0.088_302_46 * vermelho + 0.281_718_85 * verde + 0.629_978_7 * azul).cbrt();
    [
        0.210_454_26 * longo + 0.793_617_8 * medio - 0.004_072_047 * curto,
        1.977_998_5 * longo - 2.428_592_2 * medio + 0.450_593_7 * curto,
        0.025_904_037 * longo + 0.782_771_77 * medio - 0.808_675_77 * curto,
    ]
    .map(|valor| (valor * 1000.0).round() as i32)
}

#[cfg(test)]
mod testes {
    use image::{Rgba, RgbaImage};

    use super::*;

    #[test]
    fn duas_metades_viram_duas_cores_do_mesmo_tamanho() {
        let imagem = RgbaImage::from_fn(100, 100, |x, _| {
            if x < 50 {
                Rgba([220, 20, 20, 255])
            } else {
                Rgba([20, 40, 220, 255])
            }
        });
        let tons = principais(&DynamicImage::ImageRgba8(imagem));
        assert_eq!(tons.len(), 2);
        assert!(tons.iter().all(|tom| tom.parte == 500));
    }

    #[test]
    fn parte_transparente_nao_conta_como_cor() {
        let imagem = RgbaImage::from_fn(10, 10, |x, _| {
            Rgba([0, 200, 0, if x == 0 { 255 } else { 0 }])
        });
        let tons = principais(&DynamicImage::ImageRgba8(imagem));
        assert_eq!(
            tons,
            [Tom {
                cor: [0, 200, 0],
                parte: 1000
            }]
        );
    }
}
