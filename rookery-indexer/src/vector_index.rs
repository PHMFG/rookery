use std::collections::HashSet;

use crate::protocol::Part;
use crate::store::{Slot, VectorStore};
use crate::vector::{dot, inverse_norm};
use crate::{Candidates, Failure, ItemKey, Vector};

const COARSE_DIMENSIONS: usize = 256;
const MIN_CHECKED: usize = 500;

#[derive(Default)]
pub(crate) struct VectorIndex {
    slots: Vec<Slot>,
    numbers: Vec<i8>,
    inverses: Vec<f32>,
}

impl VectorIndex {
    pub fn load(store: &dyn VectorStore) -> Result<Self, Failure> {
        let mut vector_index = Self::default();
        store.read_all(&mut |slot, vector| vector_index.append(slot, &vector))?;
        Ok(vector_index)
    }

    pub fn size(&self) -> usize {
        self.items().len()
    }

    pub fn items(&self) -> HashSet<ItemKey> {
        self.slots.iter().map(|slot| slot.item).collect()
    }

    pub fn upsert(&mut self, new_slot: Slot, vector: &Vector) {
        match self.slots.iter().position(|other| *other == new_slot) {
            Some(slot) => {
                let numbers = prefix(vector);
                self.numbers[slot * COARSE_DIMENSIONS..][..COARSE_DIMENSIONS]
                    .copy_from_slice(numbers);
                self.inverses[slot] = inverse_norm(numbers);
            }
            None => self.append(new_slot, vector),
        }
    }

    pub fn remove(&mut self, slots: &[Slot]) {
        let removed: HashSet<_> = slots.iter().collect();
        let mut kept = 0;
        for slot in 0..self.slots.len() {
            if removed.contains(&self.slots[slot]) {
                continue;
            }
            self.slots[kept] = self.slots[slot];
            self.inverses[kept] = self.inverses[slot];
            self.numbers.copy_within(
                slot * COARSE_DIMENSIONS..(slot + 1) * COARSE_DIMENSIONS,
                kept * COARSE_DIMENSIONS,
            );
            kept += 1;
        }
        self.slots.truncate(kept);
        self.inverses.truncate(kept);
        self.numbers.truncate(kept * COARSE_DIMENSIONS);
    }

    pub fn candidates(&self, vector: &Vector, limit: usize, candidates: &Candidates) -> Vec<Slot> {
        let limit = (limit * Part::ALL.len()).max(MIN_CHECKED);
        let mut scores = match candidates {
            Candidates::All => self.scores(vector, |_| true),
            Candidates::Only(items) => {
                let items: HashSet<_> = items.iter().copied().collect();
                self.scores(vector, |item| items.contains(&item))
            }
        };
        if scores.len() > limit {
            scores.select_nth_unstable_by(limit, |(a, _), (b, _)| b.total_cmp(a));
            scores.truncate(limit);
        }
        scores
            .into_iter()
            .map(|(_, slot)| self.slots[slot])
            .collect()
    }

    fn scores(&self, vector: &Vector, accepts: impl Fn(ItemKey) -> bool) -> Vec<(f32, usize)> {
        let query = prefix(vector);
        self.numbers
            .as_chunks::<COARSE_DIMENSIONS>()
            .0
            .iter()
            .zip(&self.inverses)
            .enumerate()
            .filter(|(slot, _)| accepts(self.slots[*slot].item))
            .map(|(slot, (numbers, inverse))| (dot(query, numbers) as f32 * inverse, slot))
            .collect()
    }

    fn append(&mut self, new_slot: Slot, vector: &Vector) {
        let numbers = prefix(vector);
        self.slots.push(new_slot);
        self.numbers.extend_from_slice(numbers);
        self.inverses.push(inverse_norm(numbers));
    }
}

fn prefix(vector: &Vector) -> &[i8] {
    &vector.numbers()[..COARSE_DIMENSIONS]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector;

    fn vector(seed: u32) -> Vector {
        let numbers: Vec<f32> = (0..vector::DIMENSIONS as u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) ^ seed.wrapping_mul(40_503)) as f32)
            .map(|number| (number * 1e-3).sin())
            .collect();
        Vector::new(&numbers).expect("the wave is a valid vector")
    }

    fn item(number: u32) -> Slot {
        Slot {
            item: ItemKey::from(u128::from(number).to_be_bytes()),
            part: Part::Appearance,
        }
    }

    fn best(vector_index: &VectorIndex, vector: &Vector) -> Slot {
        let scores = vector_index.scores(vector, |_| true);
        let (_, slot) = scores
            .iter()
            .max_by(|(a, _), (b, _)| a.total_cmp(b))
            .expect("the vector index has items");
        vector_index.slots[*slot]
    }

    #[test]
    fn replacing_and_removing_apply_to_the_next_search() {
        let mut vector_index = VectorIndex::default();
        (0..600).for_each(|n| vector_index.upsert(item(n), &vector(n)));
        vector_index.remove(&[item(0), item(300), item(599)]);
        vector_index.upsert(item(1), &vector(9000));
        assert_eq!(vector_index.size(), 597);
        assert!(!vector_index.items().contains(&item(300).item));
        assert_eq!(best(&vector_index, &vector(9000)), item(1));
        assert_eq!(best(&vector_index, &vector(301)), item(301));
        assert_eq!(best(&vector_index, &vector(598)), item(598));
    }

    #[test]
    fn at_least_five_hundred_go_on_to_be_checked() {
        let mut vector_index = VectorIndex::default();
        (0..600).for_each(|n| vector_index.upsert(item(n), &vector(n)));
        let candidates = |limit| {
            vector_index
                .candidates(&vector(1), limit, &Candidates::All)
                .len()
        };
        assert_eq!([10, 260, 5000].map(candidates), [500, 520, 600]);
    }
}
