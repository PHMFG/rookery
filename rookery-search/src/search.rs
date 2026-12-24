use std::collections::HashSet;

use rookery_store::{
    Error, ItemDetails, ItemEntry, ItemId, Place, Query, Reader, Sequence, SortOrder, fold_text,
};

use crate::sync::readings;
use crate::{ParsedSearch, SemanticIndex, ToRead, Unavailable};

const SLACK: usize = 50;
const DEFAULT_LIMIT: usize = 200;
const SIMILAR: f32 = 0.14;
const WEAK_SIMILARITY: f32 = 0.08;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchMode {
    Text,
    Meaning,
    #[default]
    Everything,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    pub mode: SearchMode,
    pub sort: SortOrder,
    pub limit: usize,
    pub similar: f32,
    pub weak_similarity: f32,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            mode: SearchMode::default(),
            sort: SortOrder::default(),
            limit: DEFAULT_LIMIT,
            similar: SIMILAR,
            weak_similarity: WEAK_SIMILARITY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchMatch {
    pub entry: ItemEntry,
    pub similarity: Option<f32>,
}

#[derive(Debug, Default)]
pub struct SearchResults {
    pub matches: Vec<SearchMatch>,
    pub less_similar: Vec<SearchMatch>,
    pub semantic_unavailable: Option<Unavailable>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchReason {
    Name,
    Tag(String),
    Note,
    Annotation,
    Content,
}

pub fn search(
    reader: &Reader,
    index: &impl SemanticIndex,
    parsed: &ParsedSearch,
    options: &Search,
) -> Result<SearchResults, Error> {
    let mut results = SearchResults::default();
    if parsed.phrase.is_empty() || options.mode != SearchMode::Meaning {
        results.matches = by_text(reader, parsed, options.sort)?;
    }
    if parsed.phrase.is_empty() || options.mode == SearchMode::Text {
        return Ok(results);
    }
    match by_meaning(reader, index, parsed, options) {
        Ok(similar_items) => merge(&mut results, similar_items, options),
        Err(Unavailable::Library(error)) => return Err(error),
        Err(unavailable) => {
            results.semantic_unavailable = Some(unavailable);
            if options.mode == SearchMode::Meaning {
                results.matches = by_text(reader, parsed, options.sort)?;
            }
        }
    }
    Ok(results)
}

pub fn similar(
    reader: &Reader,
    index: &impl SemanticIndex,
    item: ItemId,
    options: &Search,
) -> Result<SearchResults, Unavailable> {
    let details = reader.details(item)?;
    let Some(reading) = readings(&details).next() else {
        return Ok(SearchResults::default());
    };
    let similar_items = index.similar(&ToRead { item, reading }, options.limit + SLACK)?;
    let mut results = SearchResults::default();
    let matches = present(reader, &similar_items)?
        .into_iter()
        .filter(|hit| hit.entry.sequence != details.sequence)
        .take(options.limit)
        .collect();
    merge(&mut results, matches, options);
    Ok(results)
}

pub fn match_reason(details: &ItemDetails, parsed: &ParsedSearch) -> MatchReason {
    let phrase = fold_text(&parsed.phrase);
    let words: Vec<&str> = phrase.split_whitespace().collect();
    let has = |text: &str| {
        let text = fold_text(text);
        words.iter().any(|word| text.contains(word))
    };
    if words.is_empty() {
        MatchReason::Content
    } else if has(&details.name) {
        MatchReason::Name
    } else if let Some(tag) = details.tags.iter().find(|tag| has(tag)) {
        MatchReason::Tag(tag.clone())
    } else if has(&details.note) {
        MatchReason::Note
    } else if details
        .annotations
        .iter()
        .any(|annotation| has(&annotation.text))
    {
        MatchReason::Annotation
    } else {
        MatchReason::Content
    }
}

fn by_text(
    reader: &Reader,
    parsed: &ParsedSearch,
    sort: SortOrder,
) -> Result<Vec<SearchMatch>, Error> {
    let query = Query {
        sort,
        ..parsed.with_words()
    };
    let mut matches = Vec::new();
    reader.for_each(&query, |entry| {
        matches.push(SearchMatch {
            entry,
            similarity: None,
        });
    })?;
    matches.shrink_to_fit();
    Ok(matches)
}

fn by_meaning(
    reader: &Reader,
    index: &impl SemanticIndex,
    parsed: &ParsedSearch,
    options: &Search,
) -> Result<Vec<SearchMatch>, Unavailable> {
    let filters = parsed.filters_only();
    let among = if filters.rules.is_empty() && filters.place == Place::Library {
        None
    } else {
        Some(reader.item_ids(&filters)?)
    };
    let similar_items = index.search(&parsed.phrase, options.limit + SLACK, among.as_deref())?;
    let mut matches = match filters.place {
        Place::Library => present(reader, &similar_items)?,
        Place::Trash => Vec::new(),
    };
    matches.truncate(options.limit);
    Ok(matches)
}

fn present(
    reader: &Reader,
    similar_items: &[crate::SimilarItem],
) -> Result<Vec<SearchMatch>, Error> {
    let items: Vec<ItemId> = similar_items
        .iter()
        .map(|similar_item| similar_item.item)
        .collect();
    let mut entries = reader.entries_for(&items)?.into_iter().peekable();
    let matches = similar_items
        .iter()
        .filter_map(|similar_item| {
            entries
                .next_if(|(item, _)| *item == similar_item.item)
                .map(|(_, entry)| SearchMatch {
                    entry,
                    similarity: Some(similar_item.similarity),
                })
        })
        .collect();
    Ok(matches)
}

fn merge(results: &mut SearchResults, similar_items: Vec<SearchMatch>, options: &Search) {
    let already_found: HashSet<Sequence> = results
        .matches
        .iter()
        .map(|hit| hit.entry.sequence)
        .collect();
    for hit in similar_items {
        if already_found.contains(&hit.entry.sequence) {
            continue;
        }
        match hit.similarity {
            Some(similarity) if similarity >= options.similar => results.matches.push(hit),
            Some(similarity) if similarity >= options.weak_similarity => {
                results.less_similar.push(hit);
            }
            _ => {}
        }
    }
}
