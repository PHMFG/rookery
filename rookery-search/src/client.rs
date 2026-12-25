use rookery_indexer::{Candidates, Client, Content, Error, Failure, ItemKey, Match, NewItem};
use rookery_store::ItemId;

use crate::{Reading, SemanticIndex, SimilarItem, ToRead, Unavailable};

impl SemanticIndex for Client {
    fn search(
        &self,
        phrase: &str,
        limit: usize,
        among: Option<&[ItemId]>,
    ) -> Result<Vec<SimilarItem>, Unavailable> {
        let candidates = among.map_or(Candidates::All, |items| Candidates::Only(item_keys(items)));
        Ok(similar_items(&self.search(phrase, limit, candidates)?))
    }

    fn similar(&self, with: &ToRead, limit: usize) -> Result<Vec<SimilarItem>, Unavailable> {
        let vector = match self.stored_vector(item_key(with.item))? {
            Some(vector) => vector,
            None => self.content_vector(content(&with.reading))?,
        };
        Ok(similar_items(&self.nearest(
            vector,
            limit,
            Candidates::All,
        )?))
    }

    fn missing(&self, items: &[ItemId]) -> Result<Vec<ItemId>, Unavailable> {
        let missing = Self::missing(self, &item_keys(items))?;
        Ok(missing.into_iter().map(item).collect())
    }

    fn store(&self, new_items: &[ToRead]) -> Result<(), Unavailable> {
        let new_items: Vec<NewItem> = new_items
            .iter()
            .map(|new_item| NewItem {
                item: item_key(new_item.item),
                content: content(&new_item.reading),
            })
            .collect();
        Ok(self.index(&new_items)?)
    }

    fn forget(&self, items: &[ItemId]) -> Result<(), Unavailable> {
        Ok(Self::forget(self, &item_keys(items))?)
    }

    fn forget_description(&self, items: &[ItemId]) -> Result<(), Unavailable> {
        Ok(Self::forget_description(self, &item_keys(items))?)
    }
}

impl From<Error> for Unavailable {
    fn from(error: Error) -> Self {
        match error {
            Error::Program(Failure::ModelMissing) => Self::ModelMissing,
            error => Self::Stopped(error.to_string()),
        }
    }
}

fn item_keys(items: &[ItemId]) -> Vec<ItemKey> {
    items.iter().copied().map(item_key).collect()
}

fn item_key(item: ItemId) -> ItemKey {
    ItemKey::from(item.bytes())
}

fn item(item_key: ItemKey) -> ItemId {
    ItemId::from_bytes(item_key.bytes())
}

fn similar_items(matches: &[Match]) -> Vec<SimilarItem> {
    matches
        .iter()
        .map(|hit| SimilarItem {
            item: item(hit.item),
            similarity: hit.similarity,
        })
        .collect()
}

fn content(reading: &Reading) -> Content {
    match reading {
        Reading::Image(path) => Content::Image(path.clone()),
        Reading::Text { title, text, file } => {
            let title = Some(title.clone()).filter(|title| !title.is_empty());
            let text = text.clone();
            match file.clone() {
                Some(file) => Content::Document { title, text, file },
                None => Content::Text { title, text },
            }
        }
    }
}
