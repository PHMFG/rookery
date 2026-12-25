use rookery_store::FileKind;

const KINDS: [(FileKind, &[&str]); 7] = [
    (FileKind::Image, &["image", "images", "photo", "photos"]),
    (FileKind::Video, &["video", "videos"]),
    (FileKind::Audio, &["audio", "sound", "music"]),
    (FileKind::Font, &["font", "fonts"]),
    (FileKind::Model3d, &["3d", "model", "models", "model3d"]),
    (FileKind::Document, &["document", "documents", "text"]),
    (FileKind::Other, &["other"]),
];

const COLORS: [([u8; 3], &[&str]); 13] = [
    ([215, 40, 40], &["red"]),
    ([240, 130, 30], &["orange"]),
    ([245, 210, 40], &["yellow"]),
    ([50, 160, 70], &["green"]),
    ([40, 190, 200], &["cyan", "teal"]),
    ([40, 90, 215], &["blue"]),
    ([125, 60, 190], &["purple", "violet"]),
    ([240, 120, 170], &["pink"]),
    ([120, 75, 45], &["brown"]),
    ([225, 205, 170], &["beige"]),
    ([15, 15, 15], &["black"]),
    ([128, 128, 128], &["gray", "grey"]),
    ([250, 250, 250], &["white"]),
];

pub(crate) fn kind(name: &str) -> Option<FileKind> {
    find(&KINDS, name)
}

pub(crate) fn color(name: &str) -> Option<[u8; 3]> {
    find(&COLORS, name).or_else(|| hex_color(name))
}

fn find<T: Copy>(list: &[(T, &[&str])], name: &str) -> Option<T> {
    list.iter()
        .find(|(_, names)| names.contains(&name))
        .map(|(value, _)| *value)
}

fn hex_color(typed: &str) -> Option<[u8; 3]> {
    let digits: Vec<u8> = typed
        .strip_prefix('#')
        .unwrap_or(typed)
        .chars()
        .map(|letter| letter.to_digit(16).map(|digit| digit as u8))
        .collect::<Option<_>>()?;
    match digits[..] {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [r, s, g, h, b, c] => Some([r * 16 + s, g * 16 + h, b * 16 + c]),
        _ => None,
    }
}

pub(crate) fn bytes(source: &str) -> Option<u64> {
    let end = source
        .find(|letter: char| letter.is_alphabetic())
        .unwrap_or(source.len());
    let (number, unit) = source.split_at(end);
    let number = number.trim();
    if groups_thousands(number) {
        return None;
    }
    let number: f64 = number.replace(',', ".").parse().ok()?;
    let multiplier = match unit {
        "" | "b" => 1.0,
        "k" | "kb" => 1e3,
        "m" | "mb" => 1e6,
        "g" | "gb" => 1e9,
        _ => return None,
    };
    (number >= 0.0 && number.is_finite()).then_some((number * multiplier) as u64)
}

fn groups_thousands(number: &str) -> bool {
    number
        .split_once(',')
        .is_some_and(|(_, after)| after.len() > 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_can_be_a_name_or_a_code() {
        assert_eq!(color("blue"), Some([40, 90, 215]));
        assert_eq!(color("grey"), color("gray"));
        assert_eq!(color("#fa0"), Some([255, 170, 0]));
        assert_eq!(color("336699"), Some([51, 102, 153]));
        assert_eq!(color("bluish"), None);
        assert_eq!(color("#12"), None);
    }

    #[test]
    fn a_size_accepts_a_comma_and_a_unit() {
        assert_eq!(bytes("2mb"), Some(2_000_000));
        assert_eq!(bytes("1,5 gb"), Some(1_500_000_000));
        assert_eq!(bytes("300"), Some(300));
        for bad in ["", "mb", "2 liters", "-3mb", "inf", "1,000kb", "1,000,000"] {
            assert_eq!(bytes(bad), None, "{bad}");
        }
    }
}
