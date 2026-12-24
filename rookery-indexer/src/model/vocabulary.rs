use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;

const COMECO: u32 = 2;
const FIM: u32 = 1;
const ESPACO: char = '▁';

#[derive(Deserialize, PartialEq, Eq, Hash)]
struct Pedaco<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Deserialize)]
struct Tabelas<'a> {
    #[serde(borrow)]
    vocab: HashMap<Pedaco<'a>, u32>,
    #[serde(borrow)]
    merges: Vec<(Pedaco<'a>, Pedaco<'a>)>,
}

#[derive(Deserialize)]
struct Arquivo<'a> {
    #[serde(borrow)]
    model: Tabelas<'a>,
}

struct Uniao {
    esquerda: u32,
    direita: u32,
    ordem: u32,
    juntos: u32,
}

pub(super) struct Vocabulario {
    letras: HashMap<char, u32>,
    bytes: Vec<u32>,
    unioes: Vec<Uniao>,
}

impl Vocabulario {
    pub fn abrir(caminho: &Path) -> io::Result<Self> {
        Self::ler(&fs::read_to_string(caminho)?)
    }

    fn ler(texto: &str) -> io::Result<Self> {
        let Arquivo { model: tabelas } = serde_json::from_str(texto)?;
        let codigo = |pedaco: &str| {
            tabelas
                .vocab
                .get(&Pedaco(Cow::Borrowed(pedaco)))
                .copied()
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("o vocabulário não tem {pedaco:?}"),
                    )
                })
        };
        let letras = tabelas
            .vocab
            .iter()
            .filter_map(|(Pedaco(pedaco), codigo)| {
                let mut letras = pedaco.chars();
                letras
                    .next()
                    .filter(|_| letras.next().is_none())
                    .map(|letra| (letra, *codigo))
            })
            .collect();
        let bytes = (0..=u8::MAX)
            .map(|byte| codigo(&format!("<0x{byte:02X}>")))
            .collect::<io::Result<_>>()?;
        let mut unioes = Vec::with_capacity(tabelas.merges.len());
        for (ordem, (Pedaco(esquerda), Pedaco(direita))) in (0..).zip(&tabelas.merges) {
            unioes.push(Uniao {
                esquerda: codigo(esquerda)?,
                direita: codigo(direita)?,
                ordem,
                juntos: codigo(&format!("{esquerda}{direita}"))?,
            });
        }
        unioes.sort_unstable_by_key(|uniao| (uniao.esquerda, uniao.direita, uniao.ordem));
        unioes.dedup_by_key(|uniao| (uniao.esquerda, uniao.direita));
        Ok(Self {
            letras,
            bytes,
            unioes,
        })
    }

    pub fn separar(&self, texto: &str, maximo: usize) -> Vec<u32> {
        let mut palavras = vec![COMECO];
        palavras.extend(self.juntar(self.em_letras(texto)));
        palavras.truncate(maximo.saturating_sub(1).max(1));
        palavras.push(FIM);
        palavras
    }

    fn em_letras(&self, texto: &str) -> Vec<u32> {
        let mut codigos = Vec::with_capacity(texto.len());
        for letra in texto.chars() {
            let letra = if letra == ' ' { ESPACO } else { letra };
            match self.letras.get(&letra) {
                Some(codigo) => codigos.push(*codigo),
                None => codigos.extend(
                    letra
                        .encode_utf8(&mut [0; 4])
                        .bytes()
                        .map(|byte| self.bytes[usize::from(byte)]),
                ),
            }
        }
        codigos
    }

    fn juntar(&self, codigos: Vec<u32>) -> Vec<u32> {
        let mut corrente = Corrente::nova(codigos);
        let mut fila = BinaryHeap::new();
        for lugar in 0..corrente.codigos.len() {
            fila.extend(self.proposta(&corrente, lugar));
        }
        while let Some(Reverse((ordem, lugar))) = fila.pop() {
            let Some(uniao) = self
                .uniao(&corrente, lugar)
                .filter(|uniao| uniao.ordem == ordem)
            else {
                continue;
            };
            corrente.unir(lugar, uniao.juntos);
            fila.extend(self.proposta(&corrente, lugar));
            if let Some(anterior) = corrente.anterior(lugar) {
                fila.extend(self.proposta(&corrente, anterior));
            }
        }
        corrente.restantes()
    }

    fn proposta(&self, corrente: &Corrente, lugar: usize) -> Option<Reverse<(u32, usize)>> {
        self.uniao(corrente, lugar)
            .map(|uniao| Reverse((uniao.ordem, lugar)))
    }

    fn uniao(&self, corrente: &Corrente, lugar: usize) -> Option<&Uniao> {
        let par = corrente.par(lugar)?;
        self.unioes
            .binary_search_by_key(&par, |uniao| (uniao.esquerda, uniao.direita))
            .ok()
            .map(|achado| &self.unioes[achado])
    }
}

struct Corrente {
    codigos: Vec<Option<u32>>,
    antes: Vec<usize>,
    depois: Vec<usize>,
}

impl Corrente {
    fn nova(codigos: Vec<u32>) -> Self {
        let total = codigos.len();
        Self {
            codigos: codigos.into_iter().map(Some).collect(),
            antes: (0..total).map(|lugar| lugar.wrapping_sub(1)).collect(),
            depois: (1..=total).collect(),
        }
    }

    fn par(&self, lugar: usize) -> Option<(u32, u32)> {
        let esquerda = self.codigos[lugar]?;
        let direita = (*self.codigos.get(self.depois[lugar])?)?;
        Some((esquerda, direita))
    }

    fn anterior(&self, lugar: usize) -> Option<usize> {
        Some(self.antes[lugar]).filter(|antes| *antes < self.codigos.len())
    }

    fn unir(&mut self, lugar: usize, juntos: u32) {
        let engolido = self.depois[lugar];
        let seguinte = self.depois[engolido];
        self.codigos[lugar] = Some(juntos);
        self.codigos[engolido] = None;
        self.depois[lugar] = seguinte;
        if let Some(antes) = self.antes.get_mut(seguinte) {
            *antes = lugar;
        }
    }

    fn restantes(self) -> Vec<u32> {
        self.codigos.into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn vocabulario() -> Vocabulario {
        let mut pedacos = vec!["<pad>", "<eos>", "<bos>"]
            .into_iter()
            .map(str::to_owned)
            .chain((0..=u8::MAX).map(|byte| format!("<0x{byte:02X}>")))
            .collect::<Vec<_>>();
        pedacos.extend(
            ["g", "a", "t", "o", "▁", "ga", "to", "gato", "at", "▁gato"].map(str::to_owned),
        );
        let vocab: HashMap<_, _> = pedacos.iter().zip(0_u32..).collect();
        let merges = [
            ["g", "a"],
            ["t", "o"],
            ["a", "t"],
            ["ga", "to"],
            ["▁", "gato"],
        ];
        let arquivo = serde_json::json!({ "model": { "vocab": vocab, "merges": merges } });
        Vocabulario::ler(&arquivo.to_string()).unwrap()
    }

    fn codigo(pedaco: &str) -> u32 {
        let pedacos = ["g", "a", "t", "o", "▁", "ga", "to", "gato", "at", "▁gato"];
        let lugar = pedacos
            .iter()
            .position(|outro| *outro == pedaco)
            .expect("o pedaço existe no vocabulário de teste");
        3 + 256 + lugar as u32
    }

    #[test]
    fn a_uniao_que_vem_antes_na_lista_ganha() {
        let palavras = vocabulario().separar("gato gato", 64);
        assert_eq!(palavras, [2, codigo("gato"), codigo("▁gato"), 1]);
    }

    #[test]
    fn letra_desconhecida_vira_os_bytes_dela() {
        let palavras = vocabulario().separar("é", 64);
        assert_eq!(palavras, [2, 3 + 0xC3, 3 + 0xA9, 1]);
    }

    #[test]
    fn texto_comprido_e_cortado_e_ainda_termina_com_o_fim() {
        let palavras = vocabulario().separar(&"o".repeat(100), 10);
        assert_eq!(palavras.len(), 10);
        assert_eq!(palavras.last(), Some(&1));
    }

    #[test]
    fn texto_vazio_tem_so_o_comeco_e_o_fim() {
        assert_eq!(vocabulario().separar("", 64), [2, 1]);
    }

    #[test]
    fn marca_especial_escrita_no_texto_nao_vira_comando() {
        assert!(vocabulario().separar("<eos>", 64).len() > 3);
    }
}
