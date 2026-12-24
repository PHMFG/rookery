use crate::vector::DIMENSIONS;

const BYTES: &[u8; DIMENSIONS * 4 * 3] = include_bytes!("../../centers/centers.bin");

#[derive(Clone, Copy)]
pub(super) enum Source {
    Phrase,
    Text,
    Image,
}

pub(super) struct Centers(Option<[Vec<f32>; 3]>);

impl Centers {
    pub const NONE: Self = Self(None);

    pub fn bundled() -> Self {
        let numbers: Vec<f32> = BYTES
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        Self(Some([0, 1, 2].map(|part| {
            numbers[part * DIMENSIONS..][..DIMENSIONS].to_vec()
        })))
    }

    pub fn subtract(&self, source: Source, numbers: &mut [f32]) {
        let Some([phrase, text, image]) = &self.0 else {
            return;
        };
        let center = match source {
            Source::Phrase => phrase,
            Source::Text => text,
            Source::Image => image,
        };
        let length = numbers
            .iter()
            .map(|number| number * number)
            .sum::<f32>()
            .sqrt();
        for (number, mean) in numbers.iter_mut().zip(center) {
            *number = *number / length - mean;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtracting_the_center_leaves_only_what_is_distinctive() {
        let centers = Centers::bundled();
        let Some([phrase, ..]) = &centers.0 else {
            unreachable!("os centros do modelo existem");
        };
        let length = phrase.iter().map(|number| number * number).sum::<f32>();
        assert!(length > 0.1 && length < 1.0, "{length}");
        let mut own = vec![0.0; DIMENSIONS];
        own[3] = 5.0;
        centers.subtract(Source::Phrase, &mut own);
        assert!((own[3] - (1.0 - phrase[3])).abs() < 1e-6);
        assert!((own[4] + phrase[4]).abs() < 1e-6);
    }
}
