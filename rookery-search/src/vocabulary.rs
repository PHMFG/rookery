use rookery_store::FileKind;

const TIPOS: [(FileKind, &[&str]); 7] = [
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

const CORES: [([u8; 3], &[&str]); 13] = [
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

pub(crate) fn tipo(nome: &str) -> Option<FileKind> {
    achar(&TIPOS, nome)
}

pub(crate) fn cor(nome: &str) -> Option<[u8; 3]> {
    achar(&CORES, nome).or_else(|| cor_em_hexadecimal(nome))
}

fn achar<T: Copy>(lista: &[(T, &[&str])], nome: &str) -> Option<T> {
    lista
        .iter()
        .find(|(_, nomes)| nomes.contains(&nome))
        .map(|(valor, _)| *valor)
}

fn cor_em_hexadecimal(escrita: &str) -> Option<[u8; 3]> {
    let digitos: Vec<u8> = escrita
        .strip_prefix('#')
        .unwrap_or(escrita)
        .chars()
        .map(|letra| letra.to_digit(16).map(|digito| digito as u8))
        .collect::<Option<_>>()?;
    match digitos[..] {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [r, s, g, h, b, c] => Some([r * 16 + s, g * 16 + h, b * 16 + c]),
        _ => None,
    }
}

pub(crate) fn bytes(escrito: &str) -> Option<u64> {
    let fim = escrito
        .find(|letra: char| letra.is_alphabetic())
        .unwrap_or(escrito.len());
    let (numero, unidade) = escrito.split_at(fim);
    let numero: f64 = numero.trim().replace(',', ".").parse().ok()?;
    let vezes = match unidade {
        "" | "b" => 1.0,
        "k" | "kb" => 1e3,
        "m" | "mb" => 1e6,
        "g" | "gb" => 1e9,
        _ => return None,
    };
    (numero >= 0.0 && numero.is_finite()).then_some((numero * vezes) as u64)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cor_pode_ser_nome_ou_codigo() {
        assert_eq!(cor("azul"), cor("blue"));
        assert_eq!(cor("#fa0"), Some([255, 170, 0]));
        assert_eq!(cor("336699"), Some([51, 102, 153]));
        assert_eq!(cor("azulado"), None);
        assert_eq!(cor("#12"), None);
    }

    #[test]
    fn tamanho_aceita_virgula_e_unidade() {
        assert_eq!(bytes("2mb"), Some(2_000_000));
        assert_eq!(bytes("1,5 gb"), Some(1_500_000_000));
        assert_eq!(bytes("300"), Some(300));
        for ruim in ["", "mb", "2 litros", "-3mb", "inf"] {
            assert_eq!(bytes(ruim), None, "{ruim}");
        }
    }
}
