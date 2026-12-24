const JOINER: char = '\u{200D}';

pub(crate) fn previous(text: &str, position: usize) -> usize {
    starts(&text[..position]).last().unwrap_or(0)
}

pub(crate) fn next(text: &str, position: usize) -> usize {
    starts(&text[position..])
        .nth(1)
        .map_or(text.len(), |advance| position + advance)
}

pub(crate) fn previous_word(text: &str, position: usize) -> usize {
    let before = &text[..position];
    let trimmed = before.trim_end_matches(|letter| !is_word_char(letter));
    trimmed.trim_end_matches(is_word_char).len()
}

pub(crate) fn next_word(text: &str, position: usize) -> usize {
    let after = &text[position..];
    let trimmed = after.trim_start_matches(|letter| !is_word_char(letter));
    text.len() - trimmed.trim_start_matches(is_word_char).len()
}

pub(crate) fn word_at(text: &str, position: usize) -> std::ops::Range<usize> {
    let inside = text[position..].chars().next().is_some_and(is_word_char);
    let after = if inside {
        text.len() - text[position..].trim_start_matches(is_word_char).len()
    } else if text[..position].ends_with(is_word_char) {
        position
    } else {
        return position..next(text, position);
    };
    text[..position].trim_end_matches(is_word_char).len()..after
}

fn is_word_char(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || continues(letter)
}

fn starts(text: &str) -> impl Iterator<Item = usize> + '_ {
    let mut previous = None;
    let mut flags = 0_usize;
    text.char_indices().filter_map(move |(position, letter)| {
        let join = match previous {
            None => false,
            Some(previous) => {
                letter == JOINER
                    || previous == JOINER
                    || continues(letter)
                    || (is_flag_letter(letter) && flags % 2 == 1)
                    || is_korean_syllable(previous, letter)
            }
        };
        flags = if is_flag_letter(letter) { flags + 1 } else { 0 };
        previous = Some(letter);
        (!join).then_some(position)
    })
}

fn continues(letter: char) -> bool {
    matches!(
        u32::from(letter),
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

fn is_flag_letter(letter: char) -> bool {
    matches!(letter, '\u{1F1E6}'..='\u{1F1FF}')
}

fn is_korean_syllable(previous: char, letter: char) -> bool {
    matches!(
        (previous, letter),
        (
            '\u{1100}'..='\u{115F}',
            '\u{1100}'..='\u{11A7}' | '\u{AC00}'..='\u{D7A3}'
        ) | (
            '\u{1160}'..='\u{11A7}' | '\u{AC00}'..='\u{D7A3}',
            '\u{1160}'..='\u{11FF}'
        ) | ('\u{11A8}'..='\u{11FF}', '\u{11A8}'..='\u{11FF}')
    )
}

pub(crate) fn to_utf16(text: &str, position: usize) -> usize {
    text[..position].chars().map(char::len_utf16).sum()
}

pub(crate) fn from_utf16(text: &str, position: usize) -> usize {
    let mut counted = 0;
    text.char_indices()
        .find(|(_, letter)| {
            let arrived = counted >= position;
            counted += letter.len_utf16();
            arrived
        })
        .map_or(text.len(), |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(text: &str) -> Vec<&str> {
        let mut start = 0;
        std::iter::from_fn(|| {
            let end = next(text, start);
            let piece = &text[start..end];
            start = end;
            (!piece.is_empty()).then_some(piece)
        })
        .collect()
    }

    #[test]
    fn a_separate_accent_moves_together_with_the_letter() {
        assert_eq!(pieces("a\u{303}o"), ["a\u{303}", "o"]);
        assert_eq!(previous("a\u{303}", 3), 0);
    }

    #[test]
    fn a_family_a_flag_and_a_skin_tone_are_one_letter_each() {
        assert_eq!(pieces("👩‍👧‍👦🇧🇷🇵🇹👍🏽!"), ["👩‍👧‍👦", "🇧🇷", "🇵🇹", "👍🏽", "!"]);
    }

    #[test]
    fn decomposed_korean_syllable_is_a_single_letter() {
        assert_eq!(
            pieces("\u{1112}\u{1161}\u{11AB}a"),
            ["\u{1112}\u{1161}\u{11AB}", "a"]
        );
    }

    #[test]
    fn word_goes_up_to_a_space_or_punctuation() {
        let text = "ação, reação";
        assert_eq!(previous_word(text, text.len()), 8);
        assert_eq!(previous_word(text, 8), 0);
        assert_eq!(next_word(text, 0), 6);
        assert_eq!(word_at(text, 1), 0..6);
        assert_eq!(word_at(text, text.len()), 8..text.len());
    }

    #[test]
    fn utf16_counts_the_emoji_as_two() {
        let text = "é🇧a";
        assert_eq!(to_utf16(text, text.len()), 4);
        assert_eq!(from_utf16(text, 1), 2);
        assert_eq!(from_utf16(text, 3), 6);
        assert_eq!(from_utf16(text, 99), text.len());
    }
}
