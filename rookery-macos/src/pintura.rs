use std::ptr;

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceSRGB,
};

const CANAIS: usize = 4;
const BITS_POR_CANAL: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pintura {
    pub largura: u32,
    pub altura: u32,
    pub rgba: Vec<u8>,
}

impl Pintura {
    #[expect(
        unsafe_code,
        reason = "o macOS pinta em uma memória nossa, do tamanho exato que o pedido descreve"
    )]
    pub(crate) fn em_srgb(imagem: &CGImage) -> Option<Self> {
        let (largura, altura) = (CGImage::width(Some(imagem)), CGImage::height(Some(imagem)));
        let bytes_da_linha = largura.checked_mul(CANAIS)?;
        let mut rgba = vec![0; bytes_da_linha.checked_mul(altura)?];
        let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
        let tela = unsafe {
            CGBitmapContextCreate(
                ptr::from_mut(rgba.as_mut_slice()).cast(),
                largura,
                altura,
                BITS_POR_CANAL,
                bytes_da_linha,
                Some(&srgb),
                CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
            )
        }?;
        let tudo = CGRect {
            origin: CGPoint::ZERO,
            size: CGSize {
                width: largura as f64,
                height: altura as f64,
            },
        };
        CGContext::draw_image(Some(&tela), tudo, Some(imagem));
        drop(tela);
        separar_a_transparencia(&mut rgba);
        Some(Self {
            largura: u32::try_from(largura).ok()?,
            altura: u32::try_from(altura).ok()?,
            rgba,
        })
    }
}

fn separar_a_transparencia(rgba: &mut [u8]) {
    let (pontos, _) = rgba.as_chunks_mut::<CANAIS>();
    for [cor @ .., opacidade] in pontos {
        let opacidade = u16::from(*opacidade);
        if (1..u16::from(u8::MAX)).contains(&opacidade) {
            for canal in cor {
                let inteiro = (u16::from(*canal) * u16::from(u8::MAX) + opacidade / 2) / opacidade;
                *canal = inteiro.min(u16::from(u8::MAX)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::separar_a_transparencia;

    #[test]
    fn a_cor_volta_ao_valor_de_antes_da_transparencia() {
        let mut pontos = [100, 50, 0, 128, 7, 7, 7, 255, 0, 0, 0, 0];
        separar_a_transparencia(&mut pontos);
        assert_eq!(pontos, [199, 100, 0, 128, 7, 7, 7, 255, 0, 0, 0, 0]);
    }
}
