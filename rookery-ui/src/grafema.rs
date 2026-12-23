const LIGADOR: char = '\u{200D}';

pub(crate) fn anterior(texto: &str, posicao: usize) -> usize {
    inicios(&texto[..posicao]).last().unwrap_or(0)
}

pub(crate) fn seguinte(texto: &str, posicao: usize) -> usize {
    inicios(&texto[posicao..])
        .nth(1)
        .map_or(texto.len(), |avanco| posicao + avanco)
}

pub(crate) fn palavra_anterior(texto: &str, posicao: usize) -> usize {
    let antes = &texto[..posicao];
    let sem_espaco = antes.trim_end_matches(|letra| !de_palavra(letra));
    sem_espaco.trim_end_matches(de_palavra).len()
}

pub(crate) fn palavra_seguinte(texto: &str, posicao: usize) -> usize {
    let depois = &texto[posicao..];
    let sem_espaco = depois.trim_start_matches(|letra| !de_palavra(letra));
    texto.len() - sem_espaco.trim_start_matches(de_palavra).len()
}

pub(crate) fn palavra_em(texto: &str, posicao: usize) -> std::ops::Range<usize> {
    let dentro = texto[posicao..].chars().next().is_some_and(de_palavra);
    let depois = if dentro {
        texto.len() - texto[posicao..].trim_start_matches(de_palavra).len()
    } else if texto[..posicao].ends_with(de_palavra) {
        posicao
    } else {
        return posicao..seguinte(texto, posicao);
    };
    texto[..posicao].trim_end_matches(de_palavra).len()..depois
}

fn de_palavra(letra: char) -> bool {
    letra.is_alphanumeric() || letra == '_' || continua(letra)
}

fn inicios(texto: &str) -> impl Iterator<Item = usize> + '_ {
    let mut passada = None;
    let mut bandeiras = 0_usize;
    texto.char_indices().filter_map(move |(posicao, letra)| {
        let junta = match passada {
            None => false,
            Some(passada) => {
                letra == LIGADOR
                    || passada == LIGADOR
                    || continua(letra)
                    || (bandeira(letra) && bandeiras % 2 == 1)
                    || silaba_coreana(passada, letra)
            }
        };
        bandeiras = if bandeira(letra) { bandeiras + 1 } else { 0 };
        passada = Some(letra);
        (!junta).then_some(posicao)
    })
}

fn continua(letra: char) -> bool {
    matches!(
        u32::from(letra),
        0x0300..=0x036F
            | 0x0483..=0x0489
            | 0x0591..=0x05BD
            | 0x05BF
            | 0x05C1..=0x05C2
            | 0x05C4..=0x05C5
            | 0x05C7
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0670
            | 0x0E31
            | 0x0E34..=0x0E3A
            | 0x0E47..=0x0E4E
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0x3099..=0x309A
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x1F3FB..=0x1F3FF
            | 0xE0020..=0xE007F
    )
}

fn bandeira(letra: char) -> bool {
    matches!(letra, '\u{1F1E6}'..='\u{1F1FF}')
}

fn silaba_coreana(passada: char, letra: char) -> bool {
    matches!(
        (passada, letra),
        (
            '\u{1100}'..='\u{115F}',
            '\u{1100}'..='\u{11A7}' | '\u{AC00}'..='\u{D7A3}'
        ) | (
            '\u{1160}'..='\u{11A7}' | '\u{AC00}'..='\u{D7A3}',
            '\u{1160}'..='\u{11FF}'
        ) | ('\u{11A8}'..='\u{11FF}', '\u{11A8}'..='\u{11FF}')
    )
}

pub(crate) fn para_utf16(texto: &str, posicao: usize) -> usize {
    texto[..posicao].chars().map(char::len_utf16).sum()
}

pub(crate) fn de_utf16(texto: &str, posicao: usize) -> usize {
    let mut contadas = 0;
    texto
        .char_indices()
        .find(|(_, letra)| {
            let chegou = contadas >= posicao;
            contadas += letra.len_utf16();
            chegou
        })
        .map_or(texto.len(), |(indice, _)| indice)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pedacos(texto: &str) -> Vec<&str> {
        let mut inicio = 0;
        std::iter::from_fn(|| {
            let fim = seguinte(texto, inicio);
            let pedaco = &texto[inicio..fim];
            inicio = fim;
            (!pedaco.is_empty()).then_some(pedaco)
        })
        .collect()
    }

    #[test]
    fn acento_separado_anda_junto_com_a_letra() {
        assert_eq!(pedacos("a\u{303}o"), ["a\u{303}", "o"]);
        assert_eq!(anterior("a\u{303}", 3), 0);
    }

    #[test]
    fn familia_bandeira_e_tom_de_pele_sao_uma_letra_so() {
        assert_eq!(pedacos("👩‍👧‍👦🇧🇷🇵🇹👍🏽!"), ["👩‍👧‍👦", "🇧🇷", "🇵🇹", "👍🏽", "!"]);
    }

    #[test]
    fn silaba_coreana_decomposta_e_uma_letra_so() {
        assert_eq!(
            pedacos("\u{1112}\u{1161}\u{11AB}a"),
            ["\u{1112}\u{1161}\u{11AB}", "a"]
        );
    }

    #[test]
    fn palavra_vai_ate_o_espaco_ou_a_pontuacao() {
        let texto = "ação, reação";
        assert_eq!(palavra_anterior(texto, texto.len()), 8);
        assert_eq!(palavra_anterior(texto, 8), 0);
        assert_eq!(palavra_seguinte(texto, 0), 6);
        assert_eq!(palavra_em(texto, 1), 0..6);
        assert_eq!(palavra_em(texto, texto.len()), 8..texto.len());
    }

    #[test]
    fn utf16_conta_o_emoji_como_dois() {
        let texto = "é🇧a";
        assert_eq!(para_utf16(texto, texto.len()), 4);
        assert_eq!(de_utf16(texto, 1), 2);
        assert_eq!(de_utf16(texto, 3), 6);
        assert_eq!(de_utf16(texto, 99), texto.len());
    }
}
