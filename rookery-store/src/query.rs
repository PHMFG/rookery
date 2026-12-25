use std::collections::BTreeSet;

use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

use crate::colors::perceptual;
use crate::organize::tag_key;
use crate::text_folding::fold_text;
use crate::{FileKind, FolderId, Rating};

const MIN_INDEXED_LETTERS: usize = 3;
const NEAR_DISTANCE: i64 = 150 * 150;
const MIN_VISIBLE_SHARE: i64 = 80;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Query {
    pub rules: Vec<Rule>,
    pub combine: Combine,
    pub place: Place,
    pub sort: SortOrder,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    #[default]
    All,
    Any,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    Library,
    Trash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    Newest,
    Oldest,
    Name,
    Largest,
    TopRated,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Text(String),
    Phrase(String),
    FileKind(FileKind),
    Format(String),
    Tag(String),
    TagIgnoringAccents(String),
    Untagged,
    Folder(FolderId),
    Unfiled,
    MinRating(Rating),
    NearColor([u8; 3]),
    BytesAtLeast(u64),
    BytesAtMost(u64),
    AddedSince(i64),
    AddedUntil(i64),
    Not(Box<Rule>),
    All(Vec<Rule>),
    Any(Vec<Rule>),
}

pub(crate) struct SqlQuery {
    pub where_clause: String,
    pub order_by: &'static str,
    pub values: Vec<Value>,
}

impl Query {
    pub fn with(mut self, rule: Rule) -> Self {
        self.rules.push(rule);
        self
    }

    pub(crate) fn translate(&self) -> SqlQuery {
        let mut values = Vec::new();
        let place = match self.place {
            Place::Library => "item.trashed_at IS NULL",
            Place::Trash => "item.trashed_at IS NOT NULL",
        };
        let where_clause = if self.rules.is_empty() {
            place.to_owned()
        } else {
            let rules = join_rules(&self.rules, self.combine, &mut values);
            format!("{place} AND {rules}")
        };
        SqlQuery {
            where_clause,
            order_by: self.sort.translate(),
            values,
        }
    }
}

impl SortOrder {
    const fn translate(self) -> &'static str {
        match self {
            Self::Newest => "item.sequence DESC",
            Self::Oldest => "item.sequence",
            Self::Name => "item.name COLLATE alphabetical, item.sequence DESC",
            Self::Largest => "content.bytes DESC, item.sequence DESC",
            Self::TopRated => "item.rating DESC, item.sequence DESC",
        }
    }
}

impl Rule {
    fn translate(&self, values: &mut Vec<Value>) -> String {
        match self {
            Self::Text(text) => translate_text(text, values),
            Self::Phrase(phrase) => {
                translate_fragment(&fold_text(phrase).replace('\0', " "), values)
            }
            Self::FileKind(kind) => compare("content.kind = ?", i64::from(kind.code()), values),
            Self::Format(format) => compare(
                "content.extension = ?",
                format.trim_start_matches('.').to_ascii_lowercase(),
                values,
            ),
            Self::Tag(name) => compare(
                "item.sequence IN (
                     SELECT item_tag.item FROM item_tag
                     JOIN tag ON tag.id = item_tag.tag
                     WHERE tag.key = ?)",
                tag_key(name),
                values,
            ),
            Self::TagIgnoringAccents(name) => compare(
                "item.sequence IN (
                     SELECT item_tag.item FROM item_tag
                     JOIN tag ON tag.id = item_tag.tag
                     WHERE fold_text(tag.key) = ?)",
                fold_text(&tag_key(name)),
                values,
            ),
            Self::Untagged => "item.sequence NOT IN (SELECT item FROM item_tag)".to_owned(),
            Self::Folder(folder) => compare(
                "item.sequence IN (
                     WITH RECURSIVE inside (id) AS (
                         SELECT id FROM folder WHERE id = ? AND trashed_at IS NULL
                         UNION SELECT folder.id FROM folder JOIN inside ON folder.parent = inside.id
                         WHERE folder.trashed_at IS NULL
                     )
                     SELECT item_folder.item FROM item_folder
                     JOIN inside ON inside.id = item_folder.folder)",
                folder.bytes().to_vec(),
                values,
            ),
            Self::Unfiled => "item.sequence NOT IN (
                     SELECT item_folder.item FROM item_folder
                     JOIN folder ON folder.id = item_folder.folder
                     WHERE folder.trashed_at IS NULL)"
                .to_owned(),
            Self::MinRating(minimum) => {
                compare("item.rating >= ?", i64::from(minimum.stars()), values)
            }
            Self::NearColor(color) => translate_color(*color, values),
            Self::BytesAtLeast(bytes) => compare("content.bytes >= ?", saturate(*bytes), values),
            Self::BytesAtMost(bytes) => compare("content.bytes <= ?", saturate(*bytes), values),
            Self::AddedSince(when) => compare("item.added_at >= ?", *when, values),
            Self::AddedUntil(when) => compare("item.added_at <= ?", *when, values),
            Self::Not(rule) => format!("NOT ({})", rule.translate(values)),
            Self::All(rules) => join_rules(rules, Combine::All, values),
            Self::Any(rules) => join_rules(rules, Combine::Any, values),
        }
    }
}

fn join_rules(rules: &[Rule], combine: Combine, values: &mut Vec<Value>) -> String {
    let (link, empty) = match combine {
        Combine::All => (" AND ", "1"),
        Combine::Any => (" OR ", "0"),
    };
    let conditions: Vec<String> = rules.iter().map(|rule| rule.translate(values)).collect();
    join_conditions(&conditions, link, empty)
}

fn join_conditions(conditions: &[String], link: &str, empty: &str) -> String {
    match conditions {
        [] => empty.to_owned(),
        [only] => format!("({only})"),
        _ => {
            let (half, rest) = conditions.split_at(conditions.len() / 2);
            format!(
                "({}{link}{})",
                join_conditions(half, link, empty),
                join_conditions(rest, link, empty)
            )
        }
    }
}

fn compare(condition: &str, value: impl Into<Value>, values: &mut Vec<Value>) -> String {
    values.push(value.into());
    condition.to_owned()
}

fn saturate(bytes: u64) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn translate_text(text: &str, values: &mut Vec<Value>) -> String {
    let text = fold_text(text);
    let words: BTreeSet<&str> = text
        .split(|letter: char| letter.is_whitespace() || letter.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let conditions: Vec<String> = words
        .into_iter()
        .map(|word| translate_fragment(word, values))
        .collect();
    join_conditions(&conditions, " AND ", "1")
}

fn translate_fragment(fragment: &str, values: &mut Vec<Value>) -> String {
    let (in_item, value) = if fragment.chars().count() >= MIN_INDEXED_LETTERS {
        (
            "SELECT rowid FROM search_index WHERE search_index MATCH ?",
            format!("\"{}\"", fragment.replace('"', "\"\"")),
        )
    } else {
        (
            "SELECT item FROM search_text WHERE instr(content, ?) > 0",
            fragment.to_owned(),
        )
    };
    values.extend([value, fragment.to_owned()].map(Value::from));
    format!(
        "item.sequence IN ({in_item}
             UNION ALL SELECT item FROM annotation WHERE instr(folded, ?) > 0)"
    )
}

fn translate_color(color: [u8; 3], values: &mut Vec<Value>) -> String {
    let [lightness, green_red, blue_yellow] = perceptual(color).map(i64::from);
    values.extend(
        [
            MIN_VISIBLE_SHARE,
            lightness,
            lightness,
            green_red,
            green_red,
            blue_yellow,
            blue_yellow,
            NEAR_DISTANCE,
        ]
        .map(Value::from),
    );
    "item.fingerprint IN (
         SELECT fingerprint FROM color WHERE share >= ?
         AND (lightness - ?) * (lightness - ?) / 4
           + (green_red - ?) * (green_red - ?)
           + (blue_yellow - ?) * (blue_yellow - ?) <= ?)"
        .to_owned()
}
