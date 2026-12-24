use crate::vector::NUMEROS;

const BYTES: &[u8; NUMEROS * 4 * 3] = include_bytes!("../../centers/centers.bin");

#[derive(Clone, Copy)]
pub(super) enum Origem {
    Frase,
    Texto,
    Imagem,
}

pub(super) struct Centros(Option<[Vec<f32>; 3]>);

impl Centros {
    pub const NENHUM: Self = Self(None);

    pub fn do_modelo() -> Self {
        let numeros: Vec<f32> = BYTES
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        Self(Some(
            [0, 1, 2].map(|parte| numeros[parte * NUMEROS..][..NUMEROS].to_vec()),
        ))
    }

    pub fn tirar(&self, origem: Origem, numeros: &mut [f32]) {
        let Some([frase, texto, imagem]) = &self.0 else {
            return;
        };
        let centro = match origem {
            Origem::Frase => frase,
            Origem::Texto => texto,
            Origem::Imagem => imagem,
        };
        let tamanho = numeros
            .iter()
            .map(|numero| numero * numero)
            .sum::<f32>()
            .sqrt();
        for (numero, comum) in numeros.iter_mut().zip(centro) {
            *numero = *numero / tamanho - comum;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn tirar_o_centro_deixa_so_o_que_e_proprio() {
        let centros = Centros::do_modelo();
        let Some([frase, ..]) = &centros.0 else {
            unreachable!("os centros do modelo existem");
        };
        let tamanho = frase.iter().map(|numero| numero * numero).sum::<f32>();
        assert!(tamanho > 0.1 && tamanho < 1.0, "{tamanho}");
        let mut proprio = vec![0.0; NUMEROS];
        proprio[3] = 5.0;
        centros.tirar(Origem::Frase, &mut proprio);
        assert!((proprio[3] - (1.0 - frase[3])).abs() < 1e-6);
        assert!((proprio[4] + frase[4]).abs() < 1e-6);
    }
}
