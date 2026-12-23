use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::fallible_streaming_iterator::FallibleStreamingIterator;
use rusqlite::hooks::Action;
use rusqlite::session::{ChangesetItem, ChangesetIter};
use rusqlite::types::{Value, ValueRef};

use crate::{Erro, Impressao};

type Chave = (String, Vec<Vec<u8>>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sorte {
    Entrou,
    Saiu,
    Mudou,
}

pub(crate) struct Linha {
    pub tabela: String,
    pub sorte: Sorte,
    chave: Vec<usize>,
    antes: Vec<Option<Value>>,
    depois: Vec<Option<Value>>,
}

pub(crate) fn ler(mudancas: &[u8]) -> Result<Vec<Linha>, Erro> {
    let mut entrada = mudancas;
    let entrada: &mut dyn std::io::Read = &mut entrada;
    let mut linhas = ChangesetIter::start_strm(&entrada)?;
    let mut lidas = Vec::new();
    while let Some(linha) = linhas.next()? {
        lidas.push(Linha::ler(linha)?);
    }
    Ok(lidas)
}

impl Linha {
    fn ler(linha: &ChangesetItem) -> Result<Self, Erro> {
        let operacao = linha.op()?;
        let colunas = usize::try_from(operacao.number_of_columns()).unwrap_or(0);
        let sorte = match operacao.code() {
            Action::SQLITE_INSERT => Sorte::Entrou,
            Action::SQLITE_DELETE => Sorte::Saiu,
            _ => Sorte::Mudou,
        };
        let valores = |existe: bool, ler: &dyn Fn(usize) -> rusqlite::Result<Value>| {
            (0..colunas)
                .map(|coluna| existe.then(|| ler(coluna).ok()).flatten())
                .collect()
        };
        Ok(Self {
            tabela: operacao.table_name().to_owned(),
            sorte,
            chave: linha
                .pk()?
                .iter()
                .enumerate()
                .filter(|(_, faz_parte)| **faz_parte != 0)
                .map(|(coluna, _)| coluna)
                .collect(),
            antes: valores(sorte != Sorte::Entrou, &|coluna| {
                possuir(linha.old_value(coluna)?)
            }),
            depois: valores(sorte != Sorte::Saiu, &|coluna| {
                possuir(linha.new_value(coluna)?)
            }),
        })
    }

    pub fn valor(&self, coluna: usize) -> Option<&Value> {
        self.antes
            .get(coluna)
            .and_then(Option::as_ref)
            .or_else(|| self.depois.get(coluna).and_then(Option::as_ref))
    }

    pub fn impressoes(&self, coluna: usize) -> impl Iterator<Item = Impressao> {
        [&self.antes, &self.depois]
            .into_iter()
            .filter_map(move |valores| match valores.get(coluna) {
                Some(Some(Value::Blob(bytes))) => bytes.as_slice().try_into().ok(),
                _ => None,
            })
            .map(Impressao::nova)
    }

    pub fn identidade(&self) -> Option<Vec<u8>> {
        self.valor(0).map(em_bytes)
    }

    pub fn ligacao(&self) -> Option<(i64, Vec<u8>)> {
        match (self.valor(0), self.valor(1)) {
            (Some(Value::Integer(item)), Some(outro)) => Some((*item, em_bytes(outro))),
            _ => None,
        }
    }

    fn endereco(&self) -> Chave {
        let chave = self
            .chave
            .iter()
            .filter_map(|coluna| self.valor(*coluna))
            .map(em_bytes)
            .collect();
        (self.tabela.clone(), chave)
    }

    fn colunas_mudadas(&self) -> BTreeSet<usize> {
        self.depois
            .iter()
            .enumerate()
            .filter_map(|(coluna, valor)| valor.as_ref().map(|_| coluna))
            .collect()
    }
}

enum Parte {
    Inteira,
    Colunas(BTreeSet<usize>),
}

#[derive(Default)]
pub(crate) struct Tocadas(HashMap<Chave, Parte>);

impl Tocadas {
    pub fn por(linhas: &[Linha]) -> Self {
        let partes = linhas.iter().map(|linha| {
            let parte = if linha.sorte == Sorte::Mudou {
                Parte::Colunas(linha.colunas_mudadas())
            } else {
                Parte::Inteira
            };
            (linha.endereco(), parte)
        });
        Self(partes.collect())
    }

    pub fn cruzam(&self, outras: &Self) -> bool {
        self.0.iter().any(|(chave, parte)| {
            outras
                .0
                .get(chave)
                .is_some_and(|outra| match (parte, outra) {
                    (Parte::Colunas(minhas), Parte::Colunas(delas)) => !minhas.is_disjoint(delas),
                    _ => true,
                })
        })
    }
}

pub(crate) fn que_entraram<'a>(linhas: &'a [Linha], tabela: &'a str) -> HashSet<Vec<u8>> {
    linhas
        .iter()
        .filter(|linha| linha.tabela == tabela && linha.sorte == Sorte::Entrou)
        .filter_map(Linha::identidade)
        .collect()
}

fn em_bytes(valor: &Value) -> Vec<u8> {
    match valor {
        Value::Null => Vec::new(),
        Value::Integer(numero) => numero.to_le_bytes().to_vec(),
        Value::Real(numero) => numero.to_le_bytes().to_vec(),
        Value::Text(texto) => texto.clone().into_bytes(),
        Value::Blob(bytes) => bytes.clone(),
    }
}

fn possuir(valor: ValueRef<'_>) -> rusqlite::Result<Value> {
    Ok(valor.try_into()?)
}
