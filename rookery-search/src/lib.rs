#![doc = include_str!("../../docs/public/search.md")]

mod client;
mod filter;
mod index;
mod parse;
mod search;
mod split;
mod sync;
mod vocabulary;

pub use index::{Reading, SemanticIndex, SimilarItem, ToRead, Unavailable};
pub use parse::{Filter, ParsedSearch, SearchNotice, parse};
pub use search::{
    MatchReason, Search, SearchMatch, SearchMode, SearchResults, match_reason, search, similar,
};
pub use sync::bring_up_to_date;
