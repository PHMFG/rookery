use rookery_store::{Error, Folder, Place, Query, Rule};

use crate::filter::{FilterKey, Understood};
use crate::split::{Piece, split};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedSearch {
    pub filters: Vec<Filter>,
    pub words: Vec<Rule>,
    pub phrase: String,
    pub place: Place,
    pub notices: Vec<SearchNotice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    pub source: String,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchNotice {
    pub source: String,
    pub hint: &'static str,
}

impl ParsedSearch {
    pub fn filters_only(&self) -> Query {
        Query {
            rules: self
                .filters
                .iter()
                .flat_map(|filter| filter.rules.iter().cloned())
                .collect(),
            place: self.place,
            ..Query::default()
        }
    }

    pub fn with_words(&self) -> Query {
        let mut query = self.filters_only();
        query.rules.extend(self.words.iter().cloned());
        query
    }
}

pub fn parse(source: &str, folders: &[Folder]) -> Result<ParsedSearch, Error> {
    let mut parsed = ParsedSearch::default();
    for piece in split(source) {
        match piece.key.as_deref().and_then(FilterKey::from_name) {
            Some(key) => parsed.add_filter(piece, key, folders)?,
            None => parsed.add_word(piece),
        }
    }
    Ok(parsed)
}

impl ParsedSearch {
    fn add_filter(
        &mut self,
        piece: Piece,
        key: FilterKey,
        folders: &[Folder],
    ) -> Result<(), Error> {
        match key.interpret(&piece.value, folders)? {
            Understood::Rules(rules) if piece.negated => self.filters.push(Filter {
                source: piece.source,
                rules: vec![negate(rules)],
            }),
            Understood::Rules(rules) => self.filters.push(Filter {
                source: piece.source,
                rules,
            }),
            Understood::Place(place) => {
                if !piece.negated {
                    self.place = place;
                }
            }
            Understood::Unknown(hint) => self.notices.push(SearchNotice {
                source: piece.source,
                hint,
            }),
        }
        Ok(())
    }

    fn add_word(&mut self, piece: Piece) {
        let text = match piece.key {
            Some(key) => format!("{key}:{}", piece.value),
            None => piece.value,
        };
        let rule = if piece.quoted {
            Rule::Phrase(text.clone())
        } else {
            Rule::Text(text.clone())
        };
        if piece.negated {
            self.filters.push(Filter {
                source: piece.source,
                rules: vec![negate(vec![rule])],
            });
            return;
        }
        self.words.push(rule);
        if !self.phrase.is_empty() {
            self.phrase.push(' ');
        }
        self.phrase.push_str(&text);
    }
}

fn negate(mut rules: Vec<Rule>) -> Rule {
    match (rules.pop(), rules.pop()) {
        (Some(only), None) => Rule::Not(Box::new(only)),
        (end, start) => Rule::Not(Box::new(Rule::All(start.into_iter().chain(end).collect()))),
    }
}
