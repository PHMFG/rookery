use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{
    AtlasKey, AtlasTextureId, AtlasTile, DevicePixels, HeadlessAtlas, PlatformAtlas,
    PlatformHeadlessRenderer, Result, Scene, Size,
};
use image::{Rgba, RgbaImage};

type Build<'a, 'b> = &'a mut dyn FnMut() -> Result<Option<(Size<DevicePixels>, Cow<'b, [u8]>)>>;

#[derive(Default)]
pub struct Palette {
    atlas: HeadlessAtlas,
    colors: Mutex<HashMap<AtlasTextureId, Rgba<u8>>>,
}

impl Palette {
    fn color(&self, texture: AtlasTextureId) -> Option<Rgba<u8>> {
        let colors = self.colors.lock().unwrap_or_else(PoisonError::into_inner);
        colors.get(&texture).copied()
    }
}

fn first_color(points: &[u8]) -> Option<Rgba<u8>> {
    let [blue, green, red, opacity] = *points.first_chunk()?;
    Some(Rgba([red, green, blue, opacity]))
}

impl PlatformAtlas for Palette {
    fn get_or_insert_with<'a>(
        &self,
        key: AtlasKey,
        build: Build<'_, 'a>,
    ) -> Result<Option<AtlasTile>> {
        let mut color = None;
        let plate = self.atlas.get_or_insert_with(key, &mut || {
            let built = build()?;
            color = built.as_ref().and_then(|(_, points)| first_color(points));
            Ok(built)
        })?;
        if let (Some(color), Some(plate)) = (color, &plate) {
            let mut colors = self.colors.lock().unwrap_or_else(PoisonError::into_inner);
            colors.insert(plate.texture_id, color);
        }
        Ok(plate)
    }

    fn remove(&self, key: &AtlasKey) {
        self.atlas.remove(key);
    }

    fn remove_where(&self, is_leaving: &mut dyn FnMut(&AtlasKey) -> bool) {
        self.atlas.remove_where(is_leaving);
    }

    fn texture_bytes(&self, texture: AtlasTextureId) -> usize {
        self.atlas.texture_bytes(texture)
    }

    fn take_glyphs_invalidated(&self) -> bool {
        self.atlas.take_glyphs_invalidated()
    }

    fn contains(&self, key: &AtlasKey) -> bool {
        self.atlas.contains(key)
    }
}

#[derive(Default)]
pub struct PhotoPainter {
    palette: Arc<Palette>,
}

impl PlatformHeadlessRenderer for PhotoPainter {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> Result<RgbaImage> {
        let mut screen = RgbaImage::new(size.width.0 as u32, size.height.0 as u32);
        for photo in &scene.polychrome_sprites {
            let Some(color) = self.palette.color(photo.tile.texture_id) else {
                continue;
            };
            let place = photo.bounds.intersect(&photo.content_mask.bounds);
            let (start, end) = (place.origin, place.bottom_right());
            let columns = u32::from(start.x)..u32::from(end.x).min(screen.width());
            let rows = u32::from(start.y)..u32::from(end.y).min(screen.height());
            for (x, y) in rows.flat_map(|y| columns.clone().map(move |x| (x, y))) {
                screen.put_pixel(x, y, color);
            }
        }
        Ok(screen)
    }

    fn render_scene(&mut self, _scene: &Scene, _size: Size<DevicePixels>) -> Result<()> {
        Ok(())
    }

    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        Arc::clone(&self.palette) as Arc<dyn PlatformAtlas>
    }
}
