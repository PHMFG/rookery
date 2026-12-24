use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, Rgb, RgbImage};

use crate::Falha;

pub(crate) const LADO_DO_QUADRO: u32 = 16;
pub(crate) const QUADROS_POR_PEDACO: u32 = 3;
const LADO_DO_PEDACO: u32 = LADO_DO_QUADRO * QUADROS_POR_PEDACO;
const MAIS_PEDACOS: u32 = 280;
const LADO_DO_DESENHO: u32 = 1024;

pub struct Imagem {
    largura: u32,
    altura: u32,
    cores: Vec<u8>,
}

impl Imagem {
    pub fn abrir(caminho: &Path) -> Result<Self, Falha> {
        let desenho = rookery_preview::abrir(caminho, LADO_DO_DESENHO)
            .map_err(|falha| Falha::Ilegivel(falha.to_string()))?;
        let (largura, altura) = medidas(desenho.imagem.width(), desenho.imagem.height());
        let cores = sobre_o_branco(&desenho.imagem);
        let cores = image::imageops::resize(&cores, largura, altura, FilterType::CatmullRom);
        Ok(Self {
            largura,
            altura,
            cores: cores.into_raw(),
        })
    }

    pub(crate) const fn quadros(&self) -> (u32, u32) {
        (self.largura / LADO_DO_QUADRO, self.altura / LADO_DO_QUADRO)
    }

    pub fn cores(&self) -> &[u8] {
        &self.cores
    }
}

fn sobre_o_branco(imagem: &DynamicImage) -> RgbImage {
    if !imagem.color().has_alpha() {
        return imagem.to_rgb8();
    }
    let imagem = imagem.to_rgba8();
    RgbImage::from_fn(imagem.width(), imagem.height(), |x, y| {
        let [vermelho, verde, azul, opacidade] = imagem.get_pixel(x, y).0.map(u32::from);
        let branco = u32::from(u8::MAX);
        Rgb([vermelho, verde, azul]
            .map(|canal| ((canal * opacidade + branco * (branco - opacidade)) / branco) as u8))
    })
}

fn medidas(largura: u32, altura: u32) -> (u32, u32) {
    let (l, a) = (f64::from(largura.max(1)), f64::from(altura.max(1)));
    let area = f64::from(MAIS_PEDACOS * LADO_DO_PEDACO * LADO_DO_PEDACO);
    let fator = (area / (l * a)).sqrt() / f64::from(LADO_DO_PEDACO);
    let cabem = |lado: f64| (lado * fator).floor() as u32;
    let (colunas, linhas) = match (cabem(l), cabem(a)) {
        (0, _) => (1, ((a / l) as u32).min(MAIS_PEDACOS)),
        (_, 0) => (((l / a) as u32).min(MAIS_PEDACOS), 1),
        inteiras => inteiras,
    };
    (colunas * LADO_DO_PEDACO, linhas * LADO_DO_PEDACO)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_proporcao_fica_e_a_area_cabe_no_limite() {
        let (largura, altura) = medidas(4000, 3000);
        assert!(largura * altura <= MAIS_PEDACOS * LADO_DO_PEDACO * LADO_DO_PEDACO);
        assert!((f64::from(largura) / f64::from(altura) - 4.0 / 3.0).abs() < 0.1);
    }

    #[test]
    fn imagem_muito_fina_ainda_tem_pedacos_inteiros() {
        for (largura, altura) in [(1, 1), (10_000, 1), (1, 10_000), (1, 279), (65_535, 20)] {
            let (l, a) = medidas(largura, altura);
            assert!(l > 0 && a > 0, "{largura}x{altura} virou {l}x{a}");
            assert_eq!((l % LADO_DO_PEDACO, a % LADO_DO_PEDACO), (0, 0));
            assert!(l * a <= MAIS_PEDACOS * LADO_DO_PEDACO * LADO_DO_PEDACO);
        }
    }

    #[test]
    fn arquivo_que_nao_e_imagem_e_ilegivel() {
        let pasta = tempfile::tempdir().unwrap();
        let caminho = pasta.path().join("quebrada.png");
        std::fs::write(&caminho, b"\x89PNG\r\n\x1a\n quebrada").unwrap();
        assert!(matches!(Imagem::abrir(&caminho), Err(Falha::Ilegivel(_))));
        assert!(matches!(
            Imagem::abrir(&pasta.path().join("nenhuma.png")),
            Err(Falha::Ilegivel(_))
        ));
    }
}
