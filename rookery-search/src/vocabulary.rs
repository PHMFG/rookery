use rookery_store::FileKind;

const KINDS: [(FileKind, &[&str]); 7] = [
    (
        FileKind::Image,
        &[
            "imagem", "imagens", "foto", "fotos", "image", "images", "photo", "photos",
        ],
    ),
    (FileKind::Video, &["video", "videos"]),
    (
        FileKind::Audio,
        &[
            "audio", "audios", "som", "sons", "musica", "musicas", "sound", "music",
        ],
    ),
    (FileKind::Font, &["fonte", "fontes", "font", "fonts"]),
    (
        FileKind::Model3d,
        &["3d", "modelo", "modelos", "modelo3d", "model", "models"],
    ),
    (
        FileKind::Document,
        &[
            "documento",
            "documentos",
            "texto",
            "textos",
            "document",
            "documents",
            "text",
        ],
    ),
    (FileKind::Other, &["outro", "outros", "other"]),
];

const COLORS: [([u8; 3], &[&str]); 13] = [
    ([215, 40, 40], &["vermelho", "vermelha", "red"]),
    ([240, 130, 30], &["laranja", "orange"]),
    ([245, 210, 40], &["amarelo", "amarela", "yellow"]),
    ([50, 160, 70], &["verde", "green"]),
    ([40, 190, 200], &["ciano", "turquesa", "cyan", "teal"]),
    ([40, 90, 215], &["azul", "blue"]),
    (
        [125, 60, 190],
        &["roxo", "roxa", "violeta", "lilas", "purple", "violet"],
    ),
    ([240, 120, 170], &["rosa", "pink"]),
    ([120, 75, 45], &["marrom", "castanho", "brown"]),
    ([225, 205, 170], &["bege", "creme", "beige"]),
    ([15, 15, 15], &["preto", "preta", "black"]),
    ([128, 128, 128], &["cinza", "gray", "grey"]),
    ([250, 250, 250], &["branco", "branca", "white"]),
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
    let number: f64 = number.trim().replace(',', ".").parse().ok()?;
    let multiplier = match unit {
        "" | "b" => 1.0,
        "k" | "kb" => 1e3,
        "m" | "mb" => 1e6,
        "g" | "gb" => 1e9,
        _ => return None,
    };
    (number >= 0.0 && number.is_finite()).then_some((number * multiplier) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_can_be_a_name_or_a_code() {
        assert_eq!(color("azul"), color("blue"));
        assert_eq!(color("#fa0"), Some([255, 170, 0]));
        assert_eq!(color("336699"), Some([51, 102, 153]));
        assert_eq!(color("azulado"), None);
        assert_eq!(color("#12"), None);
    }

    #[test]
    fn a_size_accepts_a_comma_and_a_unit() {
        assert_eq!(bytes("2mb"), Some(2_000_000));
        assert_eq!(bytes("1,5 gb"), Some(1_500_000_000));
        assert_eq!(bytes("300"), Some(300));
        for bad in ["", "mb", "2 litros", "-3mb", "inf"] {
            assert_eq!(bytes(bad), None, "{bad}");
        }
    }
}
