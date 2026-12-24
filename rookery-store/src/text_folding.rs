use std::cmp::Ordering;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub fn fold_text(text: &str) -> String {
    folded_letters(text).collect()
}

fn folded_letters(text: &str) -> impl Iterator<Item = char> {
    text.nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .flat_map(char::to_lowercase)
}

pub(crate) fn tidy(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").nfc().collect()
}

pub(crate) fn compare_names(one: &str, other: &str) -> Ordering {
    let equal = one
        .bytes()
        .zip(other.bytes())
        .take_while(|(one, other)| one.is_ascii() && one.eq_ignore_ascii_case(other))
        .count();
    let (one, other) = (&one[equal..], &other[equal..]);
    match (one.bytes().next(), other.bytes().next()) {
        (Some(one), Some(other)) if one.is_ascii() && other.is_ascii() => {
            one.to_ascii_lowercase().cmp(&other.to_ascii_lowercase())
        }
        _ => folded_letters(one).cmp(folded_letters(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_and_capitals_do_not_get_in_the_way_of_search() {
        assert_eq!(fold_text("Ação do GATO"), "acao do gato");
    }

    #[test]
    fn an_accent_does_not_send_the_name_to_the_end_of_the_list() {
        let mut names = ["zebra", "Água", "gato", "aba", "Éter", "GATA"];
        names.sort_by(|one, other| compare_names(one, other));
        assert_eq!(names, ["aba", "Água", "Éter", "GATA", "gato", "zebra"]);
    }

    #[test]
    fn a_name_from_finder_equals_the_typed_one() {
        assert_eq!(fold_text("ac\u{327}a\u{303}o"), fold_text("ação"));
        assert_eq!(tidy("  ac\u{327}a\u{303}o   rara "), "ação rara");
    }
}
