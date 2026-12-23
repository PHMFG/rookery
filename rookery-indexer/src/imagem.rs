use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Limits};

use crate::Falha;

pub(crate) const LADO_DO_QUADRO: u32 = 16;
pub(crate) const QUADROS_POR_PEDACO: u32 = 3;
const LADO_DO_PEDACO: u32 = LADO_DO_QUADRO * QUADROS_POR_PEDACO;
const MAIS_PEDACOS: u32 = 280;
const MEMORIA_AO_ABRIR: u64 = 512 * 1024 * 1024;

pub struct Imagem {
    largura: u32,
    altura: u32,
    cores: Vec<u8>,
}

impl Imagem {
    pub(crate) fn abrir(caminho: &Path) -> Result<Self, Falha> {
        catch_unwind(AssertUnwindSafe(|| Self::decodificar(caminho)))
            .map_err(|_| Falha::Ilegivel("o leitor de imagens falhou".into()))?
            .map_err(|causa| Falha::Ilegivel(causa.to_string()))
    }

    fn decodificar(caminho: &Path) -> ImageResult<Self> {
        let mut leitor = ImageReader::open(caminho)?.with_guessed_format()?;
        let mut limites = Limits::default();
        limites.max_alloc = Some(MEMORIA_AO_ABRIR);
        leitor.limits(limites);
        let mut decodificador = leitor.into_decoder()?;
        let rotacao = decodificador.orientation()?;
        let mut imagem = DynamicImage::from_decoder(decodificador)?;
        imagem.apply_orientation(rotacao);
        let (largura, altura) = medidas(imagem.width(), imagem.height());
        let cores = imagem.to_rgb8();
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
