use std::collections::HashSet;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::protocol::Part;
use crate::queue::{Pending, Queue};
use crate::store::{Fingerprint, Slot, SqliteVectors, VectorStore};
use crate::vector_index::VectorIndex;
use crate::{Candidates, Content, Failure, IndexStatus, ItemKey, Match, NewItem, Vector};

pub(crate) struct Collection {
    store: Box<dyn VectorStore>,
    vector_index: VectorIndex,
    queue: Queue,
}

impl Collection {
    pub fn open(library: &Path) -> Result<Self, Failure> {
        Self::with_store(
            Box::new(SqliteVectors::open(library)?),
            Queue::open(library)?,
        )
    }

    fn with_store(store: Box<dyn VectorStore>, queue: Queue) -> Result<Self, Failure> {
        Ok(Self {
            vector_index: VectorIndex::load(store.as_ref())?,
            store,
            queue,
        })
    }

    pub fn nearest(
        &self,
        vector: &Vector,
        limit: usize,
        candidates: &Candidates,
    ) -> Result<Vec<Match>, Failure> {
        let chosen = self.vector_index.candidates(vector, limit, candidates);
        let mut matches = Vec::with_capacity(chosen.len());
        for slot in chosen {
            if let Some(stored) = self.store.read(slot)? {
                matches.push(Match {
                    item: slot.item,
                    similarity: vector.similarity(&stored),
                });
            }
        }
        matches.sort_unstable_by(|a, b| {
            b.similarity
                .total_cmp(&a.similarity)
                .then(a.item.cmp(&b.item))
        });
        let mut seen = HashSet::new();
        matches.retain(|hit| seen.insert(hit.item));
        matches.truncate(limit);
        Ok(matches)
    }

    pub fn vector_of(&self, item: ItemKey) -> Result<Option<Vector>, Failure> {
        for part in Part::ALL {
            if let Some(vector) = self.store.read(Slot { item, part })? {
                return Ok(Some(vector));
            }
        }
        Ok(None)
    }

    pub fn enqueue(&mut self, new_items: &[NewItem]) -> Result<(), Failure> {
        let mut changed = Vec::with_capacity(new_items.len());
        for new_item in new_items {
            let slot = slot_of(new_item.item, &new_item.content);
            if self.store.fingerprint(slot)? == Some(fingerprint_of(&new_item.content)?) {
                self.queue.forget(&[slot])?;
            } else {
                changed.push(new_item.clone());
            }
        }
        self.queue.push(&changed)
    }

    pub fn forget(&mut self, items: &[ItemKey]) -> Result<(), Failure> {
        let slots: Vec<Slot> = items
            .iter()
            .flat_map(|item| Part::ALL.map(|part| Slot { item: *item, part }))
            .collect();
        self.remove(&slots)
    }

    pub fn forget_description(&mut self, items: &[ItemKey]) -> Result<(), Failure> {
        let slots: Vec<Slot> = items
            .iter()
            .map(|item| Slot {
                item: *item,
                part: Part::Description,
            })
            .collect();
        self.remove(&slots)
    }

    fn remove(&mut self, slots: &[Slot]) -> Result<(), Failure> {
        self.queue.forget(slots)?;
        self.store.delete(slots)?;
        self.vector_index.remove(slots);
        Ok(())
    }

    pub fn missing(&self, items: Vec<ItemKey>) -> Result<Vec<ItemKey>, Failure> {
        let ready = self.vector_index.items();
        let mut missing = Vec::new();
        for item in items {
            if !ready.contains(&item) && !self.queue.knows(item)? {
                missing.push(item);
            }
        }
        Ok(missing)
    }

    pub fn status(&self) -> Result<IndexStatus, Failure> {
        Ok(IndexStatus {
            ready: self.vector_index.size(),
            queued: self.queue.size()?,
            damaged: self.queue.damaged()?,
        })
    }

    pub fn next_in_queue(&mut self) -> Result<Option<Pending>, Failure> {
        self.queue.next()
    }

    pub fn complete(&mut self, pending: &Pending, vector: &Vector) -> Result<(), Failure> {
        if self.queue.is_still_waiting(pending)? {
            let slot = slot_of(pending.item, &pending.content);
            let fingerprint = fingerprint_of(&pending.content)?;
            self.store.write(slot, fingerprint, vector)?;
            self.vector_index.upsert(slot, vector);
        }
        self.queue.complete(pending)
    }

    pub fn reject(&mut self, pending: &Pending, reason: &str) -> Result<(), Failure> {
        self.queue.reject(pending, reason)
    }

    pub fn put_back(&mut self, pending: &Pending) -> Result<(), Failure> {
        self.queue.put_back(pending)
    }

    pub fn release(&mut self, pending: &Pending) {
        self.queue.release(pending);
    }
}

const fn slot_of(item: ItemKey, content: &Content) -> Slot {
    Slot {
        item,
        part: content.part(),
    }
}

fn fingerprint_of(content: &Content) -> Result<Fingerprint, Failure> {
    let encoded =
        serde_json::to_vec(content).map_err(|cause| Failure::Request(cause.to_string()))?;
    Ok(Sha256::digest(encoded).into())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::vector::DIMENSIONS;

    #[derive(Default)]
    struct InMemory(BTreeMap<Slot, (Fingerprint, Vector)>);

    impl VectorStore for InMemory {
        fn read_all(&self, receive: &mut dyn FnMut(Slot, Vector)) -> Result<(), Failure> {
            self.0
                .iter()
                .for_each(|(slot, (_, vector))| receive(*slot, vector.clone()));
            Ok(())
        }

        fn read(&self, slot: Slot) -> Result<Option<Vector>, Failure> {
            Ok(self.0.get(&slot).map(|(_, vector)| vector.clone()))
        }

        fn fingerprint(&self, slot: Slot) -> Result<Option<Fingerprint>, Failure> {
            Ok(self.0.get(&slot).map(|(fingerprint, _)| *fingerprint))
        }

        fn write(
            &mut self,
            slot: Slot,
            fingerprint: Fingerprint,
            vector: &Vector,
        ) -> Result<(), Failure> {
            self.0.insert(slot, (fingerprint, vector.clone()));
            Ok(())
        }

        fn delete(&mut self, slots: &[Slot]) -> Result<(), Failure> {
            self.0.retain(|slot, _| !slots.contains(slot));
            Ok(())
        }
    }

    fn random_vector(seed: u32) -> Vector {
        let mut state = u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let numbers: Vec<f32> = (0..DIMENSIONS)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / (1_u32 << 23) as f32 - 1.0
            })
            .collect();
        Vector::new(&numbers).expect("números sorteados formam um vetor")
    }

    fn item(number: u32) -> ItemKey {
        ItemKey::from(u128::from(number).to_be_bytes())
    }

    fn appearance(number: u32) -> Slot {
        Slot {
            item: item(number),
            part: Part::Appearance,
        }
    }

    fn collection(folder: &Path, count: u32) -> Collection {
        let store = InMemory(
            (0..count)
                .map(|number| (appearance(number), ([0; 32], random_vector(number + 1))))
                .collect(),
        );
        let queue = Queue::open(folder).expect("a fila de teste abre");
        Collection::with_store(Box::new(store), queue).expect("a memória pode ser lida")
    }

    fn text(number: u32) -> NewItem {
        NewItem {
            item: item(number),
            content: Content::Text {
                title: None,
                text: "gato".into(),
            },
        }
    }

    #[test]
    fn a_vector_ranks_itself_first_among_thousands() {
        let folder = tempfile::tempdir().unwrap();
        let matches = collection(folder.path(), 3000)
            .nearest(&random_vector(1235), 10, &Candidates::All)
            .unwrap();
        assert_eq!(matches.len(), 10);
        assert_eq!(matches[0].item, item(1234));
        assert!((matches[0].similarity - 1.0).abs() < 1e-5);
        assert!(matches.is_sorted_by(|a, b| a.similarity >= b.similarity));
    }

    #[test]
    fn the_final_order_uses_all_768_numbers() {
        let folder = tempfile::tempdir().unwrap();
        let collection = collection(folder.path(), 400);
        let query = random_vector(9999);
        let mut expected: Vec<_> = (0..400)
            .map(|n| (random_vector(n + 1).similarity(&query), item(n)))
            .collect();
        expected.sort_unstable_by(|(a, _), (b, _)| b.total_cmp(a));
        let matches = collection.nearest(&query, 20, &Candidates::All).unwrap();
        assert!(
            matches
                .iter()
                .zip(&expected)
                .all(|(hit, (_, item))| hit.item == *item)
        );
    }

    #[test]
    fn the_filter_applies_before_the_best_are_chosen() {
        let folder = tempfile::tempdir().unwrap();
        let few = vec![item(5), item(2900)];
        let mut matches: Vec<_> = collection(folder.path(), 3000)
            .nearest(&random_vector(1235), 10, &Candidates::Only(few.clone()))
            .unwrap()
            .into_iter()
            .map(|hit| hit.item)
            .collect();
        matches.sort_unstable();
        assert_eq!(matches, few);
    }

    #[test]
    fn an_empty_library_returns_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let matches = collection(folder.path(), 0)
            .nearest(&random_vector(1), 10, &Candidates::All)
            .unwrap();
        assert!(matches.is_empty());
    }

    #[test]
    fn an_item_forgotten_while_being_read_does_not_come_back() {
        let folder = tempfile::tempdir().unwrap();
        let mut collection = collection(folder.path(), 0);
        collection.enqueue(&[text(1), text(2)]).unwrap();
        let being_read = collection.next_in_queue().unwrap().unwrap();
        collection.forget(&[being_read.item]).unwrap();
        collection.complete(&being_read, &random_vector(1)).unwrap();
        let status = collection.status().unwrap();
        assert_eq!((status.ready, status.queued), (0, 1));
    }

    #[test]
    fn only_the_ones_nobody_read_or_will_read_are_missing() {
        let folder = tempfile::tempdir().unwrap();
        let mut collection = collection(folder.path(), 2);
        collection.enqueue(&[text(7), text(8)]).unwrap();
        let bad = collection.next_in_queue().unwrap().unwrap();
        collection.reject(&bad, "danificado").unwrap();
        let items = [0, 1, 7, 8, 9].map(item).to_vec();
        assert_eq!(collection.missing(items).unwrap(), [item(9)]);
    }

    #[test]
    fn an_item_with_appearance_and_description_shows_once_with_its_best_score() {
        let folder = tempfile::tempdir().unwrap();
        let mut collection = collection(folder.path(), 3);
        collection.enqueue(&[text(0)]).unwrap();
        let description = collection.next_in_queue().unwrap().unwrap();
        collection
            .complete(&description, &random_vector(77))
            .unwrap();
        let matches = collection
            .nearest(&random_vector(77), 10, &Candidates::All)
            .unwrap();
        assert_eq!(matches.len(), 3);
        assert_eq!(matches[0].item, item(0));
        assert!((matches[0].similarity - 1.0).abs() < 1e-5);
        assert_eq!(collection.status().unwrap().ready, 3);
        collection.forget_description(&[item(0)]).unwrap();
        let matches = collection
            .nearest(&random_vector(1), 1, &Candidates::All)
            .unwrap();
        assert_eq!(matches[0].item, item(0));
    }

    #[test]
    fn content_equal_to_what_was_read_is_not_queued_again() {
        let folder = tempfile::tempdir().unwrap();
        let mut collection = collection(folder.path(), 0);
        collection.enqueue(&[text(1)]).unwrap();
        let pending = collection.next_in_queue().unwrap().unwrap();
        collection.complete(&pending, &random_vector(5)).unwrap();
        collection.enqueue(&[text(1)]).unwrap();
        assert_eq!(collection.status().unwrap().queued, 0);
        let changed = NewItem {
            content: Content::Text {
                title: None,
                text: "gato preto".into(),
            },
            ..text(1)
        };
        collection.enqueue(&[changed]).unwrap();
        assert_eq!(collection.status().unwrap().queued, 1);
    }
}
