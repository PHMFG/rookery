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
    #[serde(rename = "regras")]
    pub rules: Vec<Rule>,
    #[serde(rename = "juncao")]
    pub combine: Combine,
    #[serde(rename = "lugar")]
    pub place: Place,
    #[serde(rename = "ordenacao")]
    pub sort: SortOrder,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    #[serde(rename = "todas")]
    #[default]
    All,
    #[serde(rename = "qualquer")]
    Any,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[serde(rename = "biblioteca")]
    #[default]
    Library,
    #[serde(rename = "lixeira")]
    Trash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[serde(rename = "mais_novos")]
    #[default]
    Newest,
    #[serde(rename = "mais_antigos")]
    Oldest,
    #[serde(rename = "nome")]
    Name,
    #[serde(rename = "maiores")]
    Largest,
    #[serde(rename = "melhor_avaliados")]
    TopRated,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    #[serde(rename = "texto")]
    Text(String),
    #[serde(rename = "frase")]
    Phrase(String),
    #[serde(rename = "tipo")]
    FileKind(FileKind),
    #[serde(rename = "formato")]
    Format(String),
    #[serde(rename = "etiqueta")]
    Tag(String),
    #[serde(rename = "etiqueta_sem_acento")]
    TagIgnoringAccents(String),
    #[serde(rename = "sem_etiqueta")]
    Untagged,
    #[serde(rename = "pasta")]
    Folder(FolderId),
    #[serde(rename = "sem_pasta")]
    Unfiled,
    #[serde(rename = "avaliacao_minima")]
    MinRating(Rating),
    #[serde(rename = "perto_da_cor")]
    NearColor([u8; 3]),
    #[serde(rename = "bytes_desde")]
    BytesAtLeast(u64),
    #[serde(rename = "bytes_ate")]
    BytesAtMost(u64),
    #[serde(rename = "guardado_desde")]
    AddedSince(i64),
    #[serde(rename = "guardado_ate")]
    AddedUntil(i64),
    #[serde(rename = "nao")]
    Not(Box<Rule>),
    #[serde(rename = "todas")]
    All(Vec<Rule>),
    #[serde(rename = "alguma")]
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
            Place::Library => "item.lixeira_em IS NULL",
            Place::Trash => "item.lixeira_em IS NOT NULL",
        };
        let where_clause = if self.rules.is_empty() {
            place.to_owned()
        } else {
            let rules = merge_duplicates(&self.rules, self.combine, &mut values);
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
            Self::Newest => "item.ordem DESC",
            Self::Oldest => "item.ordem",
            Self::Name => "item.nome COLLATE alfabetica, item.ordem DESC",
            Self::Largest => "conteudo.bytes DESC, item.ordem DESC",
            Self::TopRated => "item.avaliacao DESC, item.ordem DESC",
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
            Self::FileKind(kind) => compare("conteudo.tipo = ?", i64::from(kind.code()), values),
            Self::Format(format) => compare(
                "conteudo.extensao = ?",
                format.trim_start_matches('.').to_ascii_lowercase(),
                values,
            ),
            Self::Tag(name) => compare(
                "item.ordem IN (
                     SELECT item_etiqueta.item FROM item_etiqueta
                     JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
                     WHERE etiqueta.chave = ?)",
                tag_key(name),
                values,
            ),
            Self::TagIgnoringAccents(name) => compare(
                "item.ordem IN (
                     SELECT item_etiqueta.item FROM item_etiqueta
                     JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
                     WHERE simplificar(etiqueta.chave) = ?)",
                fold_text(&tag_key(name)),
                values,
            ),
            Self::Untagged => "item.ordem NOT IN (SELECT item FROM item_etiqueta)".to_owned(),
            Self::Folder(folder) => compare(
                "item.ordem IN (
                     WITH RECURSIVE dentro (id) AS (
                         SELECT id FROM pasta WHERE id = ? AND lixeira_em IS NULL
                         UNION SELECT pasta.id FROM pasta JOIN dentro ON pasta.mae = dentro.id
                         WHERE pasta.lixeira_em IS NULL
                     )
                     SELECT item_pasta.item FROM item_pasta
                     JOIN dentro ON dentro.id = item_pasta.pasta)",
                folder.bytes().to_vec(),
                values,
            ),
            Self::Unfiled => "item.ordem NOT IN (
                     SELECT item_pasta.item FROM item_pasta
                     JOIN pasta ON pasta.id = item_pasta.pasta
                     WHERE pasta.lixeira_em IS NULL)"
                .to_owned(),
            Self::MinRating(minimum) => {
                compare("item.avaliacao >= ?", i64::from(minimum.stars()), values)
            }
            Self::NearColor(color) => translate_color(*color, values),
            Self::BytesAtLeast(bytes) => compare("conteudo.bytes >= ?", saturate(*bytes), values),
            Self::BytesAtMost(bytes) => compare("conteudo.bytes <= ?", saturate(*bytes), values),
            Self::AddedSince(when) => compare("item.guardado_em >= ?", *when, values),
            Self::AddedUntil(when) => compare("item.guardado_em <= ?", *when, values),
            Self::Not(rule) => format!("NOT ({})", rule.translate(values)),
            Self::All(rules) => merge_duplicates(rules, Combine::All, values),
            Self::Any(rules) => merge_duplicates(rules, Combine::Any, values),
        }
    }
}

fn merge_duplicates(rules: &[Rule], combine: Combine, values: &mut Vec<Value>) -> String {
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
            "SELECT rowid FROM busca WHERE busca MATCH ?",
            format!("\"{}\"", fragment.replace('"', "\"\"")),
        )
    } else {
        (
            "SELECT item FROM texto WHERE instr(conteudo, ?) > 0",
            fragment.to_owned(),
        )
    };
    values.extend([value, fragment.to_owned()].map(Value::from));
    format!(
        "item.ordem IN ({in_item}
             UNION ALL SELECT item FROM anotacao WHERE instr(simples, ?) > 0)"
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
    "item.impressao IN (
         SELECT impressao FROM cor WHERE parte >= ?
         AND (luz - ?) * (luz - ?) / 4
           + (verde_vermelho - ?) * (verde_vermelho - ?)
           + (azul_amarelo - ?) * (azul_amarelo - ?) <= ?)"
        .to_owned()
}
