#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    red: u8,
    green: u8,
    blue: u8,
    opacity: u8,
}

impl Color {
    pub const fn hex(rgb: u32) -> Self {
        let [_, red, green, blue] = rgb.to_be_bytes();
        Self {
            red,
            green,
            blue,
            opacity: u8::MAX,
        }
    }

    pub const fn with_opacity(self, percent: u8) -> Self {
        let percent = if percent > 100 { 100 } else { percent };
        let opacity = ((percent as u16 * 255 + 50) / 100) as u8;
        Self { opacity, ..self }
    }

    pub const fn rgba(self) -> u32 {
        u32::from_be_bytes([self.red, self.green, self.blue, self.opacity])
    }

    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn luminance(self) -> f64 {
        0.2126 * linear(self.red) + 0.7152 * linear(self.green) + 0.0722 * linear(self.blue)
    }
}

fn linear(channel: u8) -> f64 {
    let channel = f64::from(channel) / 255.0;
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opacity_goes_in_the_last_byte() {
        assert_eq!(Color::hex(0x0A0A0A).with_opacity(45).rgba(), 0x0A0A_0A73);
        assert_eq!(Color::hex(0xFFFFFF).with_opacity(200).rgba(), 0xFFFF_FFFF);
    }

    #[test]
    fn contrast_of_black_with_white_is_21() {
        let contrast = Color::hex(0x000000).contrast(Color::hex(0xFFFFFF));
        assert!((contrast - 21.0).abs() < 0.001);
    }
}
