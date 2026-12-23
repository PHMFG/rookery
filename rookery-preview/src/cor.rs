use std::sync::Arc;

use image::DynamicImage;
use moxcms::{CmsError, ColorProfile, Layout, ToneReprCurve, TransformExecutor, TransformOptions};

const PONTOS_POR_VEZ: usize = 4096;
const NIVEIS_PROVADOS: usize = 16;
const GAMA_DO_CINZA: f32 = 2.2;

type Conversor<C> = Arc<dyn TransformExecutor<C> + Send + Sync>;

pub(crate) fn passar_para_srgb(imagem: &mut DynamicImage, perfil: &[u8]) {
    let _perfil_que_nao_serve = rookery_report::tentar(|| seguir_o_perfil(imagem, perfil));
}

fn seguir_o_perfil(imagem: &mut DynamicImage, perfil: &[u8]) -> Result<(), CmsError> {
    let origem = ColorProfile::new_from_slice(perfil)?;
    match imagem {
        DynamicImage::ImageLuma8(pontos) => converter(pontos, &origem, Layout::Gray),
        DynamicImage::ImageLumaA8(pontos) => converter(pontos, &origem, Layout::GrayAlpha),
        DynamicImage::ImageRgb8(pontos) => converter(pontos, &origem, Layout::Rgb),
        DynamicImage::ImageRgba8(pontos) => converter(pontos, &origem, Layout::Rgba),
        DynamicImage::ImageLuma16(pontos) => converter(pontos, &origem, Layout::Gray),
        DynamicImage::ImageLumaA16(pontos) => converter(pontos, &origem, Layout::GrayAlpha),
        DynamicImage::ImageRgb16(pontos) => converter(pontos, &origem, Layout::Rgb),
        DynamicImage::ImageRgba16(pontos) => converter(pontos, &origem, Layout::Rgba),
        _ => Ok(()),
    }
}

fn converter<C: Canal>(
    pontos: &mut [C],
    origem: &ColorProfile,
    arranjo: Layout,
) -> Result<(), CmsError> {
    let destino = srgb(arranjo);
    if origem.color_space != destino.color_space {
        return Err(CmsError::InvalidLayout);
    }
    let conversor = C::conversor(origem, &destino, arranjo)?;
    if !muda_a_cor(&conversor, arranjo)? {
        return Ok(());
    }
    let por_vez = PONTOS_POR_VEZ * arranjo.channels();
    let mut antes = Vec::with_capacity(por_vez);
    for trecho in pontos.chunks_mut(por_vez) {
        antes.clear();
        antes.extend_from_slice(trecho);
        conversor.transform(&antes, trecho)?;
    }
    Ok(())
}

fn srgb(arranjo: Layout) -> ColorProfile {
    let colorido = ColorProfile::new_srgb();
    match arranjo {
        Layout::Gray | Layout::GrayAlpha => cinza_com_a_curva(colorido.red_trc),
        _ => colorido,
    }
}

fn cinza_com_a_curva(curva: Option<ToneReprCurve>) -> ColorProfile {
    let mut cinza = ColorProfile::new_gray_with_gamma(GAMA_DO_CINZA);
    cinza.gray_trc = curva;
    cinza
}

fn muda_a_cor<C: Canal>(conversor: &Conversor<C>, arranjo: Layout) -> Result<bool, CmsError> {
    let antes = prova::<C>(arranjo);
    let mut depois = antes.clone();
    conversor.transform(&antes, &mut depois)?;
    Ok(antes
        .into_iter()
        .zip(depois)
        .any(|(antes, depois)| antes.into().abs_diff(depois.into()) > C::UM_NIVEL))
}

fn prova<C: Canal>(arranjo: Layout) -> Vec<C> {
    let canais = arranjo.channels();
    let cores = canais - usize::from(arranjo.has_alpha());
    let passo = usize::from(u8::MAX) / (NIVEIS_PROVADOS - 1);
    let todas = (0..cores).fold(1, |total, _| total * NIVEIS_PROVADOS);
    (0..todas)
        .flat_map(|ponto| {
            (0..canais).scan(ponto, move |resto, canal| {
                let nivel = *resto % NIVEIS_PROVADOS * passo;
                *resto /= NIVEIS_PROVADOS;
                Some(if canal < cores { nivel as u8 } else { u8::MAX })
            })
        })
        .map(C::do_nivel)
        .collect()
}

trait Canal: Copy + Default + Into<u32> {
    const UM_NIVEL: u32;

    fn do_nivel(nivel: u8) -> Self;

    fn conversor(
        origem: &ColorProfile,
        destino: &ColorProfile,
        arranjo: Layout,
    ) -> Result<Conversor<Self>, CmsError>;
}

impl Canal for u8 {
    const UM_NIVEL: u32 = 1;

    fn do_nivel(nivel: u8) -> Self {
        nivel
    }

    fn conversor(
        origem: &ColorProfile,
        destino: &ColorProfile,
        arranjo: Layout,
    ) -> Result<Conversor<Self>, CmsError> {
        origem.create_transform_8bit(arranjo, destino, arranjo, TransformOptions::default())
    }
}

impl Canal for u16 {
    const UM_NIVEL: u32 = 257;

    fn do_nivel(nivel: u8) -> Self {
        Self::from_be_bytes([nivel; 2])
    }

    fn conversor(
        origem: &ColorProfile,
        destino: &ColorProfile,
        arranjo: Layout,
    ) -> Result<Conversor<Self>, CmsError> {
        origem.create_transform_16bit(arranjo, destino, arranjo, TransformOptions::default())
    }
}
