use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{
    AtlasKey, AtlasTextureId, AtlasTile, DevicePixels, HeadlessAtlas, PlatformAtlas,
    PlatformHeadlessRenderer, Result, Scene, Size,
};
use image::{Rgba, RgbaImage};

type Construir<'a, 'b> = &'a mut dyn FnMut() -> Result<Option<(Size<DevicePixels>, Cow<'b, [u8]>)>>;

#[derive(Default)]
pub struct Paleta {
    atlas: HeadlessAtlas,
    cores: Mutex<HashMap<AtlasTextureId, Rgba<u8>>>,
}

impl Paleta {
    fn cor(&self, textura: AtlasTextureId) -> Option<Rgba<u8>> {
        let cores = self.cores.lock().unwrap_or_else(PoisonError::into_inner);
        cores.get(&textura).copied()
    }
}

fn primeira_cor(pontos: &[u8]) -> Option<Rgba<u8>> {
    let [azul, verde, vermelho, opacidade] = *pontos.first_chunk()?;
    Some(Rgba([vermelho, verde, azul, opacidade]))
}

impl PlatformAtlas for Paleta {
    fn get_or_insert_with<'a>(
        &self,
        chave: AtlasKey,
        construir: Construir<'_, 'a>,
    ) -> Result<Option<AtlasTile>> {
        let mut cor = None;
        let placa = self.atlas.get_or_insert_with(chave, &mut || {
            let construida = construir()?;
            cor = construida
                .as_ref()
                .and_then(|(_, pontos)| primeira_cor(pontos));
            Ok(construida)
        })?;
        if let (Some(cor), Some(placa)) = (cor, &placa) {
            let mut cores = self.cores.lock().unwrap_or_else(PoisonError::into_inner);
            cores.insert(placa.texture_id, cor);
        }
        Ok(placa)
    }

    fn remove(&self, chave: &AtlasKey) {
        self.atlas.remove(chave);
    }

    fn remove_where(&self, sai: &mut dyn FnMut(&AtlasKey) -> bool) {
        self.atlas.remove_where(sai);
    }

    fn texture_bytes(&self, textura: AtlasTextureId) -> usize {
        self.atlas.texture_bytes(textura)
    }

    fn take_glyphs_invalidated(&self) -> bool {
        self.atlas.take_glyphs_invalidated()
    }

    fn contains(&self, chave: &AtlasKey) -> bool {
        self.atlas.contains(chave)
    }
}

#[derive(Default)]
pub struct PintorDeFotos {
    paleta: Arc<Paleta>,
}

impl PlatformHeadlessRenderer for PintorDeFotos {
    fn render_scene_to_image(
        &mut self,
        cena: &Scene,
        tamanho: Size<DevicePixels>,
    ) -> Result<RgbaImage> {
        let mut tela = RgbaImage::new(tamanho.width.0 as u32, tamanho.height.0 as u32);
        for foto in &cena.polychrome_sprites {
            let Some(cor) = self.paleta.cor(foto.tile.texture_id) else {
                continue;
            };
            let lugar = foto.bounds.intersect(&foto.content_mask.bounds);
            let (inicio, fim) = (lugar.origin, lugar.bottom_right());
            let colunas = u32::from(inicio.x)..u32::from(fim.x).min(tela.width());
            let linhas = u32::from(inicio.y)..u32::from(fim.y).min(tela.height());
            for (x, y) in linhas.flat_map(|y| colunas.clone().map(move |x| (x, y))) {
                tela.put_pixel(x, y, cor);
            }
        }
        Ok(tela)
    }

    fn render_scene(&mut self, _cena: &Scene, _tamanho: Size<DevicePixels>) -> Result<()> {
        Ok(())
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        Arc::clone(&self.paleta) as Arc<dyn PlatformAtlas>
    }
}
