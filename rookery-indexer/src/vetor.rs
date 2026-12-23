use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::hexadecimal;

pub const NUMEROS: usize = 768;

#[derive(Clone, PartialEq, Eq)]
pub struct Vetor(Box<[i8; NUMEROS]>);

impl Vetor {
    pub fn novo(numeros: &[f32]) -> Option<Self> {
        let maior = numeros.iter().fold(0.0_f32, |maior, n| maior.max(n.abs()));
        let certos = numeros.len() == NUMEROS && numeros.iter().all(|n| n.is_finite());
        if !certos || !maior.is_normal() {
            return None;
        }
        let mut vetor = [0; NUMEROS];
        for (guardado, numero) in vetor.iter_mut().zip(numeros) {
            *guardado = (numero / maior * f32::from(i8::MAX)).round() as i8;
        }
        Some(Self(Box::new(vetor)))
    }

    pub fn semelhanca(&self, outro: &Self) -> f32 {
        produto(self.numeros(), outro.numeros()) as f32
            * inverso_do_tamanho(self.numeros())
            * inverso_do_tamanho(outro.numeros())
    }

    pub fn unitario(&self) -> impl Iterator<Item = f32> {
        let inverso = inverso_do_tamanho(self.numeros());
        self.0
            .iter()
            .map(move |numero| f32::from(*numero) * inverso)
    }

    pub(crate) fn numeros(&self) -> &[i8; NUMEROS] {
        &self.0
    }

    pub(crate) fn em_bytes(&self) -> [u8; NUMEROS] {
        self.0.map(i8::cast_unsigned)
    }

    pub(crate) fn de_bytes(bytes: [u8; NUMEROS]) -> Self {
        Self(Box::new(bytes.map(u8::cast_signed)))
    }
}

impl fmt::Debug for Vetor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vetor({:?}…)", &self.0[..4])
    }
}

impl Serialize for Vetor {
    fn serialize<S: Serializer>(&self, destino: S) -> Result<S::Ok, S::Error> {
        destino.serialize_str(&hexadecimal::escrever(&self.em_bytes()))
    }
}

impl<'de> Deserialize<'de> for Vetor {
    fn deserialize<D: Deserializer<'de>>(origem: D) -> Result<Self, D::Error> {
        hexadecimal::deserializar(origem).map(Self::de_bytes)
    }
}

pub(crate) fn produto(a: &[i8], b: &[i8]) -> i32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| i32::from(*a) * i32::from(*b))
        .sum()
}

pub(crate) fn inverso_do_tamanho(numeros: &[i8]) -> f32 {
    match produto(numeros, numeros) {
        0 => 0.0,
        quadrado => (quadrado as f32).sqrt().recip(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn onda(passo: f32) -> Vec<f32> {
        (0..NUMEROS).map(|i| (i as f32 * passo).sin()).collect()
    }

    fn exata(a: &[f32], b: &[f32]) -> f32 {
        let produto = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        produto(a, b) / (produto(a, a) * produto(b, b)).sqrt()
    }

    #[test]
    fn um_byte_por_numero_muda_pouco_a_semelhanca() {
        let (a, b) = (onda(0.31), onda(0.312));
        let guardada = Vetor::novo(&a)
            .unwrap()
            .semelhanca(&Vetor::novo(&b).unwrap());
        assert!((guardada - exata(&a, &b)).abs() < 1e-3, "{guardada}");
    }

    #[test]
    fn vetor_igual_tem_semelhanca_um() {
        let vetor = Vetor::novo(&onda(0.7)).unwrap();
        assert!((vetor.semelhanca(&vetor) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn numeros_invalidos_nao_viram_vetor() {
        assert!(Vetor::novo(&[0.0; NUMEROS]).is_none());
        assert!(Vetor::novo(&[1.0; 10]).is_none());
        let mut quebrado = onda(0.3);
        quebrado[5] = f32::NAN;
        assert!(Vetor::novo(&quebrado).is_none());
        quebrado[5] = f32::INFINITY;
        assert!(Vetor::novo(&quebrado).is_none());
    }
}
