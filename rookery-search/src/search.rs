use std::collections::HashSet;

use rookery_store::{
    Error, ItemDetails, ItemEntry, ItemId, Place, Query, Reader, Sequence, SortOrder, fold_text,
};

use crate::sync::leituras;
use crate::{Escrito, Falta, Indice, ParaLer};

const FOLGA: usize = 50;
const QUANTOS: usize = 200;
const PARECIDO: f32 = 0.14;
const POUCO_PARECIDO: f32 = 0.08;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modo {
    Texto,
    Significado,
    #[default]
    Tudo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pesquisa {
    pub modo: Modo,
    pub ordenacao: SortOrder,
    pub quantos: usize,
    pub parecido: f32,
    pub pouco_parecido: f32,
}

impl Default for Pesquisa {
    fn default() -> Self {
        Self {
            modo: Modo::default(),
            ordenacao: SortOrder::default(),
            quantos: QUANTOS,
            parecido: PARECIDO,
            pouco_parecido: POUCO_PARECIDO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Achado {
    pub entrada: ItemEntry,
    pub semelhanca: Option<f32>,
}

#[derive(Debug, Default)]
pub struct Resultado {
    pub achados: Vec<Achado>,
    pub menos_parecidos: Vec<Achado>,
    pub sem_significado: Option<Falta>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Motivo {
    Nome,
    Etiqueta(String),
    Nota,
    Anotacao,
    Conteudo,
}

pub fn pesquisar(
    leitor: &Reader,
    indice: &impl Indice,
    escrito: &Escrito,
    pesquisa: &Pesquisa,
) -> Result<Resultado, Error> {
    let mut resultado = Resultado::default();
    if escrito.frase.is_empty() || pesquisa.modo != Modo::Significado {
        resultado.achados = por_texto(leitor, escrito, pesquisa.ordenacao)?;
    }
    if escrito.frase.is_empty() || pesquisa.modo == Modo::Texto {
        return Ok(resultado);
    }
    match por_significado(leitor, indice, escrito, pesquisa) {
        Ok(semelhantes) => juntar(&mut resultado, semelhantes, pesquisa),
        Err(Falta::Biblioteca(erro)) => return Err(erro),
        Err(falta) => {
            resultado.sem_significado = Some(falta);
            if pesquisa.modo == Modo::Significado {
                resultado.achados = por_texto(leitor, escrito, pesquisa.ordenacao)?;
            }
        }
    }
    Ok(resultado)
}

pub fn parecidos(
    leitor: &Reader,
    indice: &impl Indice,
    item: ItemId,
    pesquisa: &Pesquisa,
) -> Result<Resultado, Falta> {
    let ficha = leitor.details(item)?;
    let Some(leitura) = leituras(&ficha).next() else {
        return Ok(Resultado::default());
    };
    let semelhantes = indice.parecidos(&ParaLer { item, leitura }, pesquisa.quantos + FOLGA)?;
    let mut resultado = Resultado::default();
    let achados = presentes(leitor, &semelhantes)?
        .into_iter()
        .filter(|achado| achado.entrada.sequence != ficha.sequence)
        .take(pesquisa.quantos)
        .collect();
    juntar(&mut resultado, achados, pesquisa);
    Ok(resultado)
}

pub fn porque(ficha: &ItemDetails, escrito: &Escrito) -> Motivo {
    let frase = fold_text(&escrito.frase);
    let palavras: Vec<&str> = frase.split_whitespace().collect();
    let tem = |texto: &str| {
        let texto = fold_text(texto);
        palavras.iter().any(|palavra| texto.contains(palavra))
    };
    if palavras.is_empty() {
        Motivo::Conteudo
    } else if tem(&ficha.name) {
        Motivo::Nome
    } else if let Some(etiqueta) = ficha.tags.iter().find(|etiqueta| tem(etiqueta)) {
        Motivo::Etiqueta(etiqueta.clone())
    } else if tem(&ficha.note) {
        Motivo::Nota
    } else if ficha.annotations.iter().any(|anotacao| tem(&anotacao.text)) {
        Motivo::Anotacao
    } else {
        Motivo::Conteudo
    }
}

fn por_texto(
    leitor: &Reader,
    escrito: &Escrito,
    ordenacao: SortOrder,
) -> Result<Vec<Achado>, Error> {
    let consulta = Query {
        sort: ordenacao,
        ..escrito.com_palavras()
    };
    let mut achados = Vec::new();
    leitor.for_each(&consulta, |entrada| {
        achados.push(Achado {
            entrada,
            semelhanca: None,
        });
    })?;
    achados.shrink_to_fit();
    Ok(achados)
}

fn por_significado(
    leitor: &Reader,
    indice: &impl Indice,
    escrito: &Escrito,
    pesquisa: &Pesquisa,
) -> Result<Vec<Achado>, Falta> {
    let filtros = escrito.so_filtros();
    let entre = if filtros.rules.is_empty() && filtros.place == Place::Library {
        None
    } else {
        Some(leitor.item_ids(&filtros)?)
    };
    let semelhantes =
        indice.procurar(&escrito.frase, pesquisa.quantos + FOLGA, entre.as_deref())?;
    let mut achados = match filtros.place {
        Place::Library => presentes(leitor, &semelhantes)?,
        Place::Trash => Vec::new(),
    };
    achados.truncate(pesquisa.quantos);
    Ok(achados)
}

fn presentes(leitor: &Reader, semelhantes: &[crate::Semelhante]) -> Result<Vec<Achado>, Error> {
    let itens: Vec<ItemId> = semelhantes
        .iter()
        .map(|semelhante| semelhante.item)
        .collect();
    let mut entradas = leitor.entries_for(&itens)?.into_iter().peekable();
    let achados = semelhantes
        .iter()
        .filter_map(|semelhante| {
            entradas
                .next_if(|(item, _)| *item == semelhante.item)
                .map(|(_, entrada)| Achado {
                    entrada,
                    semelhanca: Some(semelhante.semelhanca),
                })
        })
        .collect();
    Ok(achados)
}

fn juntar(resultado: &mut Resultado, semelhantes: Vec<Achado>, pesquisa: &Pesquisa) {
    let ja_achados: HashSet<Sequence> = resultado
        .achados
        .iter()
        .map(|achado| achado.entrada.sequence)
        .collect();
    for achado in semelhantes {
        if ja_achados.contains(&achado.entrada.sequence) {
            continue;
        }
        match achado.semelhanca {
            Some(semelhanca) if semelhanca >= pesquisa.parecido => resultado.achados.push(achado),
            Some(semelhanca) if semelhanca >= pesquisa.pouco_parecido => {
                resultado.menos_parecidos.push(achado);
            }
            _ => {}
        }
    }
}
