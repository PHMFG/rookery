use image::DynamicImage;

const MAX_COLORS: usize = 5;
const OPAQUE_ENOUGH: u8 = 128;
const STEPS: usize = 16;
const SAME_COLOR_DISTANCE: i64 = 100 * 100;
const MIN_SHARE: u16 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tone {
    pub color: [u8; 3],
    pub share: u16,
}

#[derive(Clone, Copy, Default)]
struct Bucket {
    sum: [u64; 3],
    pixel_count: u64,
}

impl Bucket {
    fn color(self) -> [u8; 3] {
        self.sum
            .map(|channel| (channel / self.pixel_count.max(1)) as u8)
    }
}

pub(crate) fn dominant_colors(image: &DynamicImage) -> Vec<Tone> {
    let image = image.to_rgba8();
    let mut buckets = vec![Bucket::default(); STEPS.pow(3)];
    let mut total = 0;
    for point in image.pixels() {
        let [red, green, blue, opacity] = point.0;
        if opacity < OPAQUE_ENOUGH {
            continue;
        }
        let position = [red, green, blue].iter().fold(0, |position, channel| {
            position * STEPS + usize::from(*channel) * STEPS / 256
        });
        let bucket = &mut buckets[position];
        for (sum, channel) in bucket.sum.iter_mut().zip([red, green, blue]) {
            *sum += u64::from(channel);
        }
        bucket.pixel_count += 1;
        total += 1;
    }
    merge_similar(buckets, total)
}

fn merge_similar(mut buckets: Vec<Bucket>, total: u64) -> Vec<Tone> {
    buckets.retain(|bucket| bucket.pixel_count > 0);
    buckets.sort_by_key(|bucket| std::cmp::Reverse(bucket.pixel_count));
    let mut chosen: Vec<([u8; 3], u64)> = Vec::with_capacity(MAX_COLORS);
    for bucket in buckets {
        let color = bucket.color();
        let similar = chosen.iter().position(|(other, _)| {
            distance(perceptual(color), perceptual(*other)) < SAME_COLOR_DISTANCE
        });
        match similar {
            Some(position) => chosen[position].1 += bucket.pixel_count,
            None if chosen.len() < MAX_COLORS => chosen.push((color, bucket.pixel_count)),
            None => {}
        }
    }
    chosen.sort_by_key(|(_, pixel_count)| std::cmp::Reverse(*pixel_count));
    chosen
        .into_iter()
        .map(|(color, pixel_count)| Tone {
            color,
            share: (pixel_count * 1000 / total.max(1)) as u16,
        })
        .filter(|tone| tone.share >= MIN_SHARE)
        .collect()
}

fn distance(one: [i32; 3], other: [i32; 3]) -> i64 {
    one.iter()
        .zip(other)
        .map(|(a, b)| i64::from(a - b).pow(2))
        .sum()
}

pub(crate) fn perceptual(color: [u8; 3]) -> [i32; 3] {
    let [red, green, blue] = color.map(|channel| {
        let channel = f32::from(channel) / 255.0;
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });
    let long = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
    let medium = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
    let short = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
    [
        0.210_454_26 * long + 0.793_617_8 * medium - 0.004_072_047 * short,
        1.977_998_5 * long - 2.428_592_2 * medium + 0.450_593_7 * short,
        0.025_904_037 * long + 0.782_771_77 * medium - 0.808_675_77 * short,
    ]
    .map(|value| (value * 1000.0).round() as i32)
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    #[test]
    fn two_halves_become_two_colors_with_equal_shares() {
        let image = RgbaImage::from_fn(100, 100, |x, _| {
            if x < 50 {
                Rgba([220, 20, 20, 255])
            } else {
                Rgba([20, 40, 220, 255])
            }
        });
        let tones = dominant_colors(&DynamicImage::ImageRgba8(image));
        assert_eq!(tones.len(), 2);
        assert!(tones.iter().all(|tone| tone.share == 500));
    }

    #[test]
    fn a_transparent_part_does_not_count_as_color() {
        let image = RgbaImage::from_fn(10, 10, |x, _| {
            Rgba([0, 200, 0, if x == 0 { 255 } else { 0 }])
        });
        let tones = dominant_colors(&DynamicImage::ImageRgba8(image));
        assert_eq!(
            tones,
            [Tone {
                color: [0, 200, 0],
                share: 1000
            }]
        );
    }
}
