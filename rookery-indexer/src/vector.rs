use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::hex;

pub const DIMENSIONS: usize = 768;

#[derive(Clone, PartialEq, Eq)]
pub struct Vector(Box<[i8; DIMENSIONS]>);

impl Vector {
    pub fn new(numbers: &[f32]) -> Option<Self> {
        let largest = numbers
            .iter()
            .fold(0.0_f32, |largest, n| largest.max(n.abs()));
        let valid = numbers.len() == DIMENSIONS && numbers.iter().all(|n| n.is_finite());
        if !valid || !largest.is_normal() {
            return None;
        }
        let mut vector = [0; DIMENSIONS];
        for (stored, number) in vector.iter_mut().zip(numbers) {
            *stored = (number / largest * f32::from(i8::MAX)).round() as i8;
        }
        Some(Self(Box::new(vector)))
    }

    pub fn similarity(&self, other: &Self) -> f32 {
        dot(self.numbers(), other.numbers()) as f32
            * inverse_norm(self.numbers())
            * inverse_norm(other.numbers())
    }

    pub fn unit(&self) -> impl Iterator<Item = f32> {
        let inverse = inverse_norm(self.numbers());
        self.0
            .iter()
            .map(move |number| f32::from(*number) * inverse)
    }

    pub(crate) fn numbers(&self) -> &[i8; DIMENSIONS] {
        &self.0
    }

    pub(crate) fn to_bytes(&self) -> [u8; DIMENSIONS] {
        self.0.map(i8::cast_unsigned)
    }

    pub(crate) fn from_bytes(bytes: [u8; DIMENSIONS]) -> Self {
        Self(Box::new(bytes.map(u8::cast_signed)))
    }
}

impl fmt::Debug for Vector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vector({:?}…)", &self.0[..4])
    }
}

impl Serialize for Vector {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&hex::encode(&self.to_bytes()))
    }
}

impl<'de> Deserialize<'de> for Vector {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        hex::deserialize(deserializer).map(Self::from_bytes)
    }
}

pub(crate) fn dot(a: &[i8], b: &[i8]) -> i32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| i32::from(*a) * i32::from(*b))
        .sum()
}

pub(crate) fn inverse_norm(numbers: &[i8]) -> f32 {
    match dot(numbers, numbers) {
        0 => 0.0,
        squared => (squared as f32).sqrt().recip(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(step: f32) -> Vec<f32> {
        (0..DIMENSIONS).map(|i| (i as f32 * step).sin()).collect()
    }

    fn exact(a: &[f32], b: &[f32]) -> f32 {
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
    }

    #[test]
    fn one_byte_per_number_barely_changes_similarity() {
        let (a, b) = (wave(0.31), wave(0.312));
        let stored = Vector::new(&a)
            .unwrap()
            .similarity(&Vector::new(&b).unwrap());
        assert!((stored - exact(&a, &b)).abs() < 1e-3, "{stored}");
    }

    #[test]
    fn an_equal_vector_has_similarity_one() {
        let vector = Vector::new(&wave(0.7)).unwrap();
        assert!((vector.similarity(&vector) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn invalid_numbers_do_not_become_a_vector() {
        assert!(Vector::new(&[0.0; DIMENSIONS]).is_none());
        assert!(Vector::new(&[1.0; 10]).is_none());
        let mut broken = wave(0.3);
        broken[5] = f32::NAN;
        assert!(Vector::new(&broken).is_none());
        broken[5] = f32::INFINITY;
        assert!(Vector::new(&broken).is_none());
    }
}
