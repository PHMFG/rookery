use std::sync::Arc;

use image::DynamicImage;
use moxcms::{CmsError, ColorProfile, Layout, ToneReprCurve, TransformExecutor, TransformOptions};

const PIXELS_PER_BATCH: usize = 4096;
const PROBED_LEVELS: usize = 16;
const GRAY_GAMMA: f32 = 2.2;

type Converter<C> = Arc<dyn TransformExecutor<C> + Send + Sync>;

pub(crate) fn convert_to_srgb(image: &mut DynamicImage, profile: &[u8]) {
    let _unusable_profile = rookery_report::catch_panic(|| apply_profile(image, profile));
}

fn apply_profile(image: &mut DynamicImage, profile: &[u8]) -> Result<(), CmsError> {
    let source = ColorProfile::new_from_slice(profile)?;
    match image {
        DynamicImage::ImageLuma8(samples) => convert(samples, &source, Layout::Gray),
        DynamicImage::ImageLumaA8(samples) => convert(samples, &source, Layout::GrayAlpha),
        DynamicImage::ImageRgb8(samples) => convert(samples, &source, Layout::Rgb),
        DynamicImage::ImageRgba8(samples) => convert(samples, &source, Layout::Rgba),
        DynamicImage::ImageLuma16(samples) => convert(samples, &source, Layout::Gray),
        DynamicImage::ImageLumaA16(samples) => convert(samples, &source, Layout::GrayAlpha),
        DynamicImage::ImageRgb16(samples) => convert(samples, &source, Layout::Rgb),
        DynamicImage::ImageRgba16(samples) => convert(samples, &source, Layout::Rgba),
        _ => Ok(()),
    }
}

fn convert<C: Channel>(
    samples: &mut [C],
    source: &ColorProfile,
    layout: Layout,
) -> Result<(), CmsError> {
    let target = srgb(layout);
    if source.color_space != target.color_space {
        return Err(CmsError::InvalidLayout);
    }
    let converter = C::converter(source, &target, layout)?;
    if !changes_colors(&converter, layout)? {
        return Ok(());
    }
    let batch_len = PIXELS_PER_BATCH * layout.channels();
    let mut before = Vec::with_capacity(batch_len);
    for chunk in samples.chunks_mut(batch_len) {
        before.clear();
        before.extend_from_slice(chunk);
        converter.transform(&before, chunk)?;
    }
    Ok(())
}

fn srgb(layout: Layout) -> ColorProfile {
    let srgb_profile = ColorProfile::new_srgb();
    match layout {
        Layout::Gray | Layout::GrayAlpha => gray_with_curve(srgb_profile.red_trc),
        _ => srgb_profile,
    }
}

fn gray_with_curve(curve: Option<ToneReprCurve>) -> ColorProfile {
    let mut gray = ColorProfile::new_gray_with_gamma(GRAY_GAMMA);
    gray.gray_trc = curve;
    gray
}

fn changes_colors<C: Channel>(converter: &Converter<C>, layout: Layout) -> Result<bool, CmsError> {
    let before = probe::<C>(layout);
    let mut after = before.clone();
    converter.transform(&before, &mut after)?;
    Ok(before
        .into_iter()
        .zip(after)
        .any(|(before, after)| before.into().abs_diff(after.into()) > C::ONE_LEVEL))
}

fn probe<C: Channel>(layout: Layout) -> Vec<C> {
    let channels = layout.channels();
    let colors = channels - usize::from(layout.has_alpha());
    let step = usize::from(u8::MAX) / (PROBED_LEVELS - 1);
    let combinations = (0..colors).fold(1, |total, _| total * PROBED_LEVELS);
    (0..combinations)
        .flat_map(|combination| {
            (0..channels).scan(combination, move |rest, channel| {
                let level = *rest % PROBED_LEVELS * step;
                *rest /= PROBED_LEVELS;
                Some(if channel < colors {
                    level as u8
                } else {
                    u8::MAX
                })
            })
        })
        .map(C::from_level)
        .collect()
}

trait Channel: Copy + Default + Into<u32> {
    const ONE_LEVEL: u32;

    fn from_level(level: u8) -> Self;

    fn converter(
        source: &ColorProfile,
        target: &ColorProfile,
        layout: Layout,
    ) -> Result<Converter<Self>, CmsError>;
}

impl Channel for u8 {
    const ONE_LEVEL: u32 = 1;

    fn from_level(level: u8) -> Self {
        level
    }

    fn converter(
        source: &ColorProfile,
        target: &ColorProfile,
        layout: Layout,
    ) -> Result<Converter<Self>, CmsError> {
        source.create_transform_8bit(layout, target, layout, TransformOptions::default())
    }
}

impl Channel for u16 {
    const ONE_LEVEL: u32 = 257;

    fn from_level(level: u8) -> Self {
        Self::from_be_bytes([level; 2])
    }

    fn converter(
        source: &ColorProfile,
        target: &ColorProfile,
        layout: Layout,
    ) -> Result<Converter<Self>, CmsError> {
        source.create_transform_16bit(layout, target, layout, TransformOptions::default())
    }
}
