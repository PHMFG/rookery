const NEGATION: char = '-';
const QUOTE: char = '"';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub source: String,
    pub negated: bool,
    pub key: Option<String>,
    pub value: String,
    pub quoted: bool,
}

pub(crate) fn split(source: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    let mut inside_quotes = false;
    for letter in source.chars().map(straighten_quote) {
        if letter == QUOTE {
            inside_quotes = !inside_quotes;
        }
        if letter.is_whitespace() && !inside_quotes {
            pieces.extend(parse_token(&std::mem::take(&mut current)));
        } else {
            current.push(letter);
        }
    }
    pieces.extend(parse_token(&current));
    pieces
}

const fn straighten_quote(letter: char) -> char {
    match letter {
        '“' | '”' | '„' => QUOTE,
        letter => letter,
    }
}

fn parse_token(source: &str) -> Option<Piece> {
    let (negated, rest) = match source.strip_prefix(NEGATION) {
        Some(rest) if !rest.is_empty() => (true, rest),
        _ => (false, source),
    };
    let key_end = rest
        .find([':', QUOTE])
        .filter(|end| *end > 0 && rest[*end..].starts_with(':'));
    let (key, value) = match key_end {
        Some(end) => (Some(rest[..end].to_owned()), &rest[end + 1..]),
        None => (None, rest),
    };
    let unquoted: String = value.chars().filter(|letter| *letter != QUOTE).collect();
    if unquoted.trim().is_empty() && key.is_none() {
        return None;
    }
    Some(Piece {
        source: source.to_owned(),
        negated,
        key,
        quoted: value.starts_with(QUOTE),
        value: unquoted.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summarize(source: &str) -> Vec<(bool, Option<String>, String)> {
        split(source)
            .into_iter()
            .map(|piece| (piece.negated, piece.key, piece.value))
            .collect()
    }

    #[test]
    fn quotes_group_and_the_minus_sign_negates() {
        assert_eq!(
            summarize(r#"gato -tag:"arte de rua" "céu azul" -"não isto""#),
            [
                (false, None, "gato".into()),
                (true, Some("tag".into()), "arte de rua".into()),
                (false, None, "céu azul".into()),
                (true, None, "não isto".into()),
            ]
        );
    }

    #[test]
    fn curly_quotes_from_the_mac_work_the_same() {
        assert_eq!(
            summarize("tag:“arte de rua”"),
            summarize(r#"tag:"arte de rua""#)
        );
    }

    #[test]
    fn half_typed_input_does_no_harm() {
        assert_eq!(summarize("  "), []);
        assert_eq!(summarize("-"), [(false, None, "-".into())]);
        assert_eq!(summarize("\"gato pre"), [(false, None, "gato pre".into())]);
        assert_eq!(
            summarize("tag:"),
            [(false, Some("tag".into()), String::new())]
        );
        assert_eq!(summarize(":x"), [(false, None, ":x".into())]);
        assert_eq!(summarize("\"a:b\""), [(false, None, "a:b".into())]);
    }
}
