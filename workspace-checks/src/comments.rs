pub struct Comment {
    pub line: usize,
    pub text: String,
}

pub fn comments(code: &str) -> Vec<Comment> {
    let bytes = code.as_bytes();
    let mut position = 0;
    let mut found = Vec::new();
    while position < bytes.len() {
        let rest = &bytes[position..];
        let length = match rest {
            [b'/', b'/', ..] => to_end_of_line(rest),
            [b'/', b'*', ..] => block(rest),
            [b'"', ..] => quoted(rest, b'"'),
            [b'\'', ..] => char_or_lifetime(rest),
            [b'r', b'"' | b'#', ..] => raw_string(rest),
            _ => 1,
        };
        if rest.starts_with(b"//") || rest.starts_with(b"/*") {
            found.push(Comment {
                line: code[..position].matches('\n').count() + 1,
                text: code[position..position + length]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_owned(),
            });
        }
        position += length;
    }
    found
}

fn to_end_of_line(rest: &[u8]) -> usize {
    rest.iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(rest.len())
}

fn block(rest: &[u8]) -> usize {
    let mut depth = 0;
    let mut position = 0;
    while position < rest.len() {
        if rest[position..].starts_with(b"/*") {
            depth += 1;
            position += 2;
        } else if rest[position..].starts_with(b"*/") {
            depth -= 1;
            position += 2;
            if depth == 0 {
                return position;
            }
        } else {
            position += 1;
        }
    }
    rest.len()
}

fn quoted(rest: &[u8], quote: u8) -> usize {
    let mut position = 1;
    while position < rest.len() {
        match rest[position] {
            b'\\' => position += 2,
            byte if byte == quote => return position + 1,
            _ => position += 1,
        }
    }
    rest.len()
}

fn char_or_lifetime(rest: &[u8]) -> usize {
    if rest.get(1) == Some(&b'\\') {
        return quoted(rest, b'\'');
    }
    let longest_char = rest.len().min(6);
    (2..longest_char)
        .find(|position| rest[*position] == b'\'')
        .filter(|end| std::str::from_utf8(&rest[1..*end]).is_ok_and(|s| s.chars().count() == 1))
        .map_or(1, |end| end + 1)
}

fn raw_string(rest: &[u8]) -> usize {
    let hashes = rest[1..].iter().take_while(|byte| **byte == b'#').count();
    if rest.get(1 + hashes) != Some(&b'"') {
        return 1;
    }
    let start = hashes + 2;
    let mut closing = vec![b'"'];
    closing.resize(hashes + 1, b'#');
    rest[start..]
        .windows(closing.len())
        .position(|window| window == closing)
        .map_or(rest.len(), |end| start + end + closing.len())
}

#[cfg(test)]
mod tests {
    use super::comments;

    fn lines(code: &str) -> Vec<usize> {
        comments(code).iter().map(|comment| comment.line).collect()
    }

    #[test]
    fn finds_the_four_kinds_of_comment() {
        let code = "//! a\n/// b\nfn f() {}\n// c\nfn g() { /* d */ }\n";
        assert_eq!(lines(code), [1, 2, 4, 5]);
    }

    #[test]
    fn address_inside_text_is_not_a_comment() {
        let code = "const A: &str = \"https://example.com\";\nconst B: &str = r#\"/* x */\"#;\n";
        assert!(lines(code).is_empty());
    }

    #[test]
    fn documentation_in_a_separate_file_is_accepted() {
        let code = "#[doc = include_str!(\"../a.md\")]\npub fn f() {}\n";
        assert!(lines(code).is_empty());
    }

    #[test]
    fn chars_and_lifetimes_do_not_confuse_the_reading() {
        let code = "fn f<'a>(x: &'a str) -> char { '\"' }\nconst B: char = '\\'';\nconst E: char = 'é';\n// here\n";
        assert_eq!(lines(code), [4]);
    }

    #[test]
    fn block_inside_a_block_counts_once() {
        let code = "/* a /* b */ c */\nfn f() {}\n// d\n";
        assert_eq!(lines(code), [1, 3]);
    }
}
