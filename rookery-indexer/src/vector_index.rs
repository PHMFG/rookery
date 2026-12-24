use std::collections::HashSet;

use crate::protocol::Parte;
use crate::store::{Armazem, Lugar};
use crate::vector::{inverso_do_tamanho, produto};
use crate::{Falha, Identidade, Onde, Vetor};

const NUMEROS: usize = 256;
const CONFERIDOS: usize = 500;

#[derive(Default)]
pub(crate) struct Peneira {
    lugares: Vec<Lugar>,
    numeros: Vec<i8>,
    inversos: Vec<f32>,
}

impl Peneira {
    pub fn carregar(armazem: &dyn Armazem) -> Result<Self, Falha> {
        let mut peneira = Self::default();
        armazem.ler_todos(&mut |lugar, vetor| peneira.acrescentar(lugar, &vetor))?;
        Ok(peneira)
    }

    pub fn tamanho(&self) -> usize {
        self.itens().len()
    }

    pub fn itens(&self) -> HashSet<Identidade> {
        self.lugares.iter().map(|lugar| lugar.item).collect()
    }

    pub fn por(&mut self, novo: Lugar, vetor: &Vetor) {
        match self.lugares.iter().position(|outro| *outro == novo) {
            Some(lugar) => {
                let numeros = comeco(vetor);
                self.numeros[lugar * NUMEROS..][..NUMEROS].copy_from_slice(numeros);
                self.inversos[lugar] = inverso_do_tamanho(numeros);
            }
            None => self.acrescentar(novo, vetor),
        }
    }

    pub fn tirar(&mut self, lugares: &[Lugar]) {
        let fora: HashSet<_> = lugares.iter().collect();
        let mut ficam = 0;
        for lugar in 0..self.lugares.len() {
            if fora.contains(&self.lugares[lugar]) {
                continue;
            }
            self.lugares[ficam] = self.lugares[lugar];
            self.inversos[ficam] = self.inversos[lugar];
            self.numeros
                .copy_within(lugar * NUMEROS..(lugar + 1) * NUMEROS, ficam * NUMEROS);
            ficam += 1;
        }
        self.lugares.truncate(ficam);
        self.inversos.truncate(ficam);
        self.numeros.truncate(ficam * NUMEROS);
    }

    pub fn candidatos(&self, vetor: &Vetor, quantos: usize, onde: &Onde) -> Vec<Lugar> {
        let quantos = (quantos * Parte::TODAS.len()).max(CONFERIDOS);
        let mut notas = match onde {
            Onde::EmTudo => self.notas(vetor, |_| true),
            Onde::Entre(itens) => {
                let itens: HashSet<_> = itens.iter().copied().collect();
                self.notas(vetor, |item| itens.contains(&item))
            }
        };
        if notas.len() > quantos {
            notas.select_nth_unstable_by(quantos, |(a, _), (b, _)| b.total_cmp(a));
            notas.truncate(quantos);
        }
        notas
            .into_iter()
            .map(|(_, lugar)| self.lugares[lugar])
            .collect()
    }

    fn notas(&self, vetor: &Vetor, aceita: impl Fn(Identidade) -> bool) -> Vec<(f32, usize)> {
        let pergunta = comeco(vetor);
        self.numeros
            .as_chunks::<NUMEROS>()
            .0
            .iter()
            .zip(&self.inversos)
            .enumerate()
            .filter(|(lugar, _)| aceita(self.lugares[*lugar].item))
            .map(|(lugar, (numeros, inverso))| (produto(pergunta, numeros) as f32 * inverso, lugar))
            .collect()
    }

    fn acrescentar(&mut self, novo: Lugar, vetor: &Vetor) {
        let numeros = comeco(vetor);
        self.lugares.push(novo);
        self.numeros.extend_from_slice(numeros);
        self.inversos.push(inverso_do_tamanho(numeros));
    }
}

fn comeco(vetor: &Vetor) -> &[i8] {
    &vetor.numeros()[..NUMEROS]
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::vector;

    fn vetor(semente: u32) -> Vetor {
        let numeros: Vec<f32> = (0..vector::NUMEROS as u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) ^ semente.wrapping_mul(40_503)) as f32)
            .map(|numero| (numero * 1e-3).sin())
            .collect();
        Vetor::novo(&numeros).expect("a onda é um vetor válido")
    }

    fn item(numero: u32) -> Lugar {
        Lugar {
            item: Identidade::from(u128::from(numero).to_be_bytes()),
            parte: Parte::Aparencia,
        }
    }

    fn melhor(peneira: &Peneira, vetor: &Vetor) -> Lugar {
        let notas = peneira.notas(vetor, |_| true);
        let (_, lugar) = notas
            .iter()
            .max_by(|(a, _), (b, _)| a.total_cmp(b))
            .expect("a peneira tem itens");
        peneira.lugares[*lugar]
    }

    #[test]
    fn trocar_e_tirar_valem_na_pesquisa_seguinte() {
        let mut peneira = Peneira::default();
        (0..600).for_each(|n| peneira.por(item(n), &vetor(n)));
        peneira.tirar(&[item(0), item(300), item(599)]);
        peneira.por(item(1), &vetor(9000));
        assert_eq!(peneira.tamanho(), 597);
        assert!(!peneira.itens().contains(&item(300).item));
        assert_eq!(melhor(&peneira, &vetor(9000)), item(1));
        assert_eq!(melhor(&peneira, &vetor(301)), item(301));
        assert_eq!(melhor(&peneira, &vetor(598)), item(598));
    }

    #[test]
    fn passam_no_minimo_quinhentos_para_a_conferencia() {
        let mut peneira = Peneira::default();
        (0..600).for_each(|n| peneira.por(item(n), &vetor(n)));
        let candidatos = |quantos| peneira.candidatos(&vetor(1), quantos, &Onde::EmTudo).len();
        assert_eq!([10, 260, 5000].map(candidatos), [500, 520, 600]);
    }
}
