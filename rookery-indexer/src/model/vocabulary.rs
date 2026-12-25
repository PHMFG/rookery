use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;

const BOS: u32 = 2;
const EOS: u32 = 1;
const SPACE: char = '▁';

#[derive(Deserialize, PartialEq, Eq, Hash)]
struct Piece<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Deserialize)]
struct Tables<'a> {
    #[serde(borrow)]
    vocab: HashMap<Piece<'a>, u32>,
    #[serde(borrow)]
    merges: Vec<(Piece<'a>, Piece<'a>)>,
}

#[derive(Deserialize)]
struct TokenizerFile<'a> {
    #[serde(borrow)]
    model: Tables<'a>,
}

struct BytePair {
    left: u32,
    right: u32,
    rank: u32,
    merged: u32,
}

pub(super) struct Vocabulary {
    letters: HashMap<char, u32>,
    bytes: Vec<u32>,
    byte_pairs: Vec<BytePair>,
}

impl Vocabulary {
    pub fn open(path: &Path) -> io::Result<Self> {
        Self::parse(&fs::read_to_string(path)?)
    }

    fn parse(text: &str) -> io::Result<Self> {
        let TokenizerFile { model: tables } = serde_json::from_str(text)?;
        let code = |piece: &str| {
            tables
                .vocab
                .get(&Piece(Cow::Borrowed(piece)))
                .copied()
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("the vocabulary has no {piece:?}"),
                    )
                })
        };
        let letters = tables
            .vocab
            .iter()
            .filter_map(|(Piece(piece), code)| {
                let mut letters = piece.chars();
                letters
                    .next()
                    .filter(|_| letters.next().is_none())
                    .map(|letter| (letter, *code))
            })
            .collect();
        let bytes = (0..=u8::MAX)
            .map(|byte| code(&format!("<0x{byte:02X}>")))
            .collect::<io::Result<_>>()?;
        let mut byte_pairs = Vec::with_capacity(tables.merges.len());
        for (rank, (Piece(left), Piece(right))) in (0..).zip(&tables.merges) {
            byte_pairs.push(BytePair {
                left: code(left)?,
                right: code(right)?,
                rank,
                merged: code(&format!("{left}{right}"))?,
            });
        }
        byte_pairs
            .sort_unstable_by_key(|byte_pair| (byte_pair.left, byte_pair.right, byte_pair.rank));
        byte_pairs.dedup_by_key(|byte_pair| (byte_pair.left, byte_pair.right));
        Ok(Self {
            letters,
            bytes,
            byte_pairs,
        })
    }

    pub fn tokenize(&self, text: &str, max: usize) -> Vec<u32> {
        let mut tokens = vec![BOS];
        tokens.extend(self.merge(self.to_letters(text)));
        tokens.truncate(max.saturating_sub(1).max(1));
        tokens.push(EOS);
        tokens
    }

    fn to_letters(&self, text: &str) -> Vec<u32> {
        let mut codes = Vec::with_capacity(text.len());
        for letter in text.chars() {
            let letter = if letter == ' ' { SPACE } else { letter };
            match self.letters.get(&letter) {
                Some(code) => codes.push(*code),
                None => codes.extend(
                    letter
                        .encode_utf8(&mut [0; 4])
                        .bytes()
                        .map(|byte| self.bytes[usize::from(byte)]),
                ),
            }
        }
        codes
    }

    fn merge(&self, codes: Vec<u32>) -> Vec<u32> {
        let mut chain = Chain::new(codes);
        let mut queue = BinaryHeap::new();
        for position in 0..chain.codes.len() {
            queue.extend(self.candidate(&chain, position));
        }
        while let Some(Reverse((rank, position))) = queue.pop() {
            let Some(byte_pair) = self
                .byte_pair(&chain, position)
                .filter(|byte_pair| byte_pair.rank == rank)
            else {
                continue;
            };
            chain.join(position, byte_pair.merged);
            queue.extend(self.candidate(&chain, position));
            if let Some(previous) = chain.previous(position) {
                queue.extend(self.candidate(&chain, previous));
            }
        }
        chain.remaining()
    }

    fn candidate(&self, chain: &Chain, position: usize) -> Option<Reverse<(u32, usize)>> {
        self.byte_pair(chain, position)
            .map(|byte_pair| Reverse((byte_pair.rank, position)))
    }

    fn byte_pair(&self, chain: &Chain, position: usize) -> Option<&BytePair> {
        let pair = chain.pair(position)?;
        self.byte_pairs
            .binary_search_by_key(&pair, |byte_pair| (byte_pair.left, byte_pair.right))
            .ok()
            .map(|index| &self.byte_pairs[index])
    }
}

struct Chain {
    codes: Vec<Option<u32>>,
    previous_links: Vec<usize>,
    next_links: Vec<usize>,
}

impl Chain {
    fn new(codes: Vec<u32>) -> Self {
        let total = codes.len();
        Self {
            codes: codes.into_iter().map(Some).collect(),
            previous_links: (0..total)
                .map(|position| position.wrapping_sub(1))
                .collect(),
            next_links: (1..=total).collect(),
        }
    }

    fn pair(&self, position: usize) -> Option<(u32, u32)> {
        let left = self.codes[position]?;
        let right = (*self.codes.get(self.next_links[position])?)?;
        Some((left, right))
    }

    fn previous(&self, position: usize) -> Option<usize> {
        Some(self.previous_links[position]).filter(|before| *before < self.codes.len())
    }

    fn join(&mut self, position: usize, merged: u32) {
        let absorbed = self.next_links[position];
        let next = self.next_links[absorbed];
        self.codes[position] = Some(merged);
        self.codes[absorbed] = None;
        self.next_links[position] = next;
        if let Some(before) = self.previous_links.get_mut(next) {
            *before = position;
        }
    }

    fn remaining(self) -> Vec<u32> {
        self.codes.into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocabulary() -> Vocabulary {
        let mut pieces = vec!["<pad>", "<eos>", "<bos>"]
            .into_iter()
            .map(str::to_owned)
            .chain((0..=u8::MAX).map(|byte| format!("<0x{byte:02X}>")))
            .collect::<Vec<_>>();
        pieces.extend(
            ["b", "o", "a", "t", "▁", "bo", "at", "boat", "oa", "▁boat"].map(str::to_owned),
        );
        let vocab: HashMap<_, _> = pieces.iter().zip(0_u32..).collect();
        let merges = [
            ["b", "o"],
            ["a", "t"],
            ["o", "a"],
            ["bo", "at"],
            ["▁", "boat"],
        ];
        let file = serde_json::json!({ "model": { "vocab": vocab, "merges": merges } });
        Vocabulary::parse(&file.to_string()).unwrap()
    }

    fn code(piece: &str) -> u32 {
        let pieces = ["b", "o", "a", "t", "▁", "bo", "at", "boat", "oa", "▁boat"];
        let position = pieces
            .iter()
            .position(|other| *other == piece)
            .expect("the piece exists in the test vocabulary");
        3 + 256 + position as u32
    }

    #[test]
    fn the_merge_listed_first_wins() {
        let tokens = vocabulary().tokenize("boat boat", 64);
        assert_eq!(tokens, [2, code("boat"), code("▁boat"), 1]);
    }

    #[test]
    fn an_unknown_letter_becomes_its_bytes() {
        let tokens = vocabulary().tokenize("é", 64);
        assert_eq!(tokens, [2, 3 + 0xC3, 3 + 0xA9, 1]);
    }

    #[test]
    fn long_text_is_truncated_and_still_ends_with_the_end_token() {
        let tokens = vocabulary().tokenize(&"o".repeat(100), 10);
        assert_eq!(tokens.len(), 10);
        assert_eq!(tokens.last(), Some(&1));
    }

    #[test]
    fn empty_text_has_only_the_start_and_end_tokens() {
        assert_eq!(vocabulary().tokenize("", 64), [2, 1]);
    }

    #[test]
    fn a_special_marker_typed_in_the_text_does_not_become_a_command() {
        assert!(vocabulary().tokenize("<eos>", 64).len() > 3);
    }
}
