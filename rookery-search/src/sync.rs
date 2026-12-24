use std::collections::BTreeSet;

use rookery_store::{ChangeKind, Condition, Error, FileKind, ItemDetails, ItemId, Query, Reader};

use crate::{Reading, SemanticIndex, ToRead, Unavailable};

const BATCH_SIZE: usize = 256;
const WITH_INNER_TEXT: [&str; 4] = ["pdf", "txt", "md", "markdown"];

pub fn bring_up_to_date(
    reader: &Reader,
    index: &impl SemanticIndex,
    since: Option<u64>,
) -> Result<u64, Unavailable> {
    let until = reader.last_change()?;
    let Some(since) = since else {
        read_missing(reader, index)?;
        return Ok(until);
    };
    let mut deleted = BTreeSet::new();
    let mut new_items = BTreeSet::new();
    let mut described = BTreeSet::new();
    for change in reader.changes_since(since)? {
        if change.kind == ChangeKind::RolledBack {
            read_missing(reader, index)?;
        }
        let Some(item) = change.item else {
            continue;
        };
        match change.kind {
            ChangeKind::Deleted => {
                new_items.remove(&item.bytes());
                described.remove(&item.bytes());
                deleted.insert(item.bytes());
            }
            ChangeKind::Added | ChangeKind::Restored | ChangeKind::Replaced => {
                new_items.insert(item.bytes());
            }
            ChangeKind::Changed => {
                described.insert(item.bytes());
            }
            ChangeKind::Trashed | ChangeKind::Organized | ChangeKind::RolledBack => {}
        }
    }
    let deleted: Vec<ItemId> = deleted.into_iter().map(ItemId::from_bytes).collect();
    if !deleted.is_empty() {
        index.forget(&deleted)?;
    }
    described.retain(|item| !new_items.contains(item));
    let new_items: Vec<ItemId> = new_items.into_iter().map(ItemId::from_bytes).collect();
    for batch in new_items.chunks(BATCH_SIZE) {
        send(reader, index, batch)?;
    }
    let described: Vec<ItemId> = described.into_iter().map(ItemId::from_bytes).collect();
    for batch in described.chunks(BATCH_SIZE) {
        describe(reader, index, batch)?;
    }
    Ok(until)
}

fn read_missing(reader: &Reader, index: &impl SemanticIndex) -> Result<(), Unavailable> {
    let items = reader.item_ids(&Query::default())?;
    for batch in items.chunks(BATCH_SIZE) {
        send(reader, index, &index.missing(batch)?)?;
    }
    Ok(())
}

fn send(reader: &Reader, index: &impl SemanticIndex, items: &[ItemId]) -> Result<(), Unavailable> {
    let mut batch = Vec::with_capacity(items.len());
    for item in items {
        if let Some(details) = details(reader, *item)? {
            batch.extend(readings(&details).map(|reading| ToRead {
                item: *item,
                reading,
            }));
        }
    }
    if batch.is_empty() {
        Ok(())
    } else {
        index.store(&batch)
    }
}

fn describe(
    reader: &Reader,
    index: &impl SemanticIndex,
    items: &[ItemId],
) -> Result<(), Unavailable> {
    let (mut with, mut without) = (Vec::new(), Vec::new());
    for item in items {
        let Some(details) = details(reader, *item)? else {
            continue;
        };
        match description(&details) {
            Some(reading) => with.push(ToRead {
                item: *item,
                reading,
            }),
            None => without.push(*item),
        }
    }
    if !with.is_empty() {
        index.store(&with)?;
    }
    if !without.is_empty() {
        index.forget_description(&without)?;
    }
    Ok(())
}

fn details(reader: &Reader, item: ItemId) -> Result<Option<ItemDetails>, Error> {
    match reader.details(item) {
        Ok(details) => Ok(Some(details)),
        Err(Error::ItemNotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

pub(crate) fn readings(details: &ItemDetails) -> impl Iterator<Item = Reading> {
    [appearance(details), description(details)]
        .into_iter()
        .flatten()
}

fn appearance(details: &ItemDetails) -> Option<Reading> {
    (details.condition == Condition::Intact).then(|| Reading::Image(details.original.clone()))
}

fn description(details: &ItemDetails) -> Option<Reading> {
    if !matches!(details.condition, Condition::Intact | Condition::NoPreview) {
        return None;
    }
    let source = [details.tags.join(", "), details.note.clone()];
    let text = source
        .iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let only_image_speaks = details.kind == FileKind::Image && text.is_empty();
    if only_image_speaks && details.condition == Condition::Intact {
        return None;
    }
    let has_inner_text = WITH_INNER_TEXT.contains(&details.format.as_str());
    Some(Reading::Text {
        title: without_extension(&details.name).to_owned(),
        text,
        file: has_inner_text.then(|| details.original.clone()),
    })
}

fn without_extension(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem).trim()
}
