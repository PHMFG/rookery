use std::collections::BTreeSet;

use rookery_store::{ChangeKind, Condition, Error, FileKind, ItemDetails, ItemId, Query, Reader};

use crate::{Falta, Indice, Leitura, ParaLer};

const LOTE: usize = 256;
const COM_TEXTO_DENTRO: [&str; 4] = ["pdf", "txt", "md", "markdown"];

pub fn por_em_dia(leitor: &Reader, indice: &impl Indice, desde: Option<u64>) -> Result<u64, Falta> {
    let ate = leitor.last_change()?;
    let Some(desde) = desde else {
        ler_os_que_faltam(leitor, indice)?;
        return Ok(ate);
    };
    let mut apagados = BTreeSet::new();
    let mut novos = BTreeSet::new();
    let mut descritos = BTreeSet::new();
    for mudanca in leitor.changes_since(desde)? {
        if mudanca.kind == ChangeKind::RolledBack {
            ler_os_que_faltam(leitor, indice)?;
        }
        let Some(item) = mudanca.item else {
            continue;
        };
        match mudanca.kind {
            ChangeKind::Deleted => {
                novos.remove(&item.bytes());
                descritos.remove(&item.bytes());
                apagados.insert(item.bytes());
            }
            ChangeKind::Added | ChangeKind::Restored | ChangeKind::Replaced => {
                novos.insert(item.bytes());
            }
            ChangeKind::Changed => {
                descritos.insert(item.bytes());
            }
            ChangeKind::Trashed | ChangeKind::Organized | ChangeKind::RolledBack => {}
        }
    }
    let apagados: Vec<ItemId> = apagados.into_iter().map(ItemId::from_bytes).collect();
    if !apagados.is_empty() {
        indice.esquecer(&apagados)?;
    }
    descritos.retain(|item| !novos.contains(item));
    let novos: Vec<ItemId> = novos.into_iter().map(ItemId::from_bytes).collect();
    for lote in novos.chunks(LOTE) {
        enviar(leitor, indice, lote)?;
    }
    let descritos: Vec<ItemId> = descritos.into_iter().map(ItemId::from_bytes).collect();
    for lote in descritos.chunks(LOTE) {
        descrever(leitor, indice, lote)?;
    }
    Ok(ate)
}

fn ler_os_que_faltam(leitor: &Reader, indice: &impl Indice) -> Result<(), Falta> {
    let itens = leitor.item_ids(&Query::default())?;
    for lote in itens.chunks(LOTE) {
        enviar(leitor, indice, &indice.faltam(lote)?)?;
    }
    Ok(())
}

fn enviar(leitor: &Reader, indice: &impl Indice, itens: &[ItemId]) -> Result<(), Falta> {
    let mut lote = Vec::with_capacity(itens.len());
    for item in itens {
        if let Some(ficha) = ficha(leitor, *item)? {
            lote.extend(leituras(&ficha).map(|leitura| ParaLer {
                item: *item,
                leitura,
            }));
        }
    }
    if lote.is_empty() {
        Ok(())
    } else {
        indice.guardar(&lote)
    }
}

fn descrever(leitor: &Reader, indice: &impl Indice, itens: &[ItemId]) -> Result<(), Falta> {
    let (mut com, mut sem) = (Vec::new(), Vec::new());
    for item in itens {
        let Some(ficha) = ficha(leitor, *item)? else {
            continue;
        };
        match descricao(&ficha) {
            Some(leitura) => com.push(ParaLer {
                item: *item,
                leitura,
            }),
            None => sem.push(*item),
        }
    }
    if !com.is_empty() {
        indice.guardar(&com)?;
    }
    if !sem.is_empty() {
        indice.esquecer_descricao(&sem)?;
    }
    Ok(())
}

fn ficha(leitor: &Reader, item: ItemId) -> Result<Option<ItemDetails>, Error> {
    match leitor.details(item) {
        Ok(ficha) => Ok(Some(ficha)),
        Err(Error::ItemNotFound) => Ok(None),
        Err(erro) => Err(erro),
    }
}

pub(crate) fn leituras(ficha: &ItemDetails) -> impl Iterator<Item = Leitura> {
    [aparencia(ficha), descricao(ficha)].into_iter().flatten()
}

fn aparencia(ficha: &ItemDetails) -> Option<Leitura> {
    (ficha.condition == Condition::Intact).then(|| Leitura::Imagem(ficha.original.clone()))
}

fn descricao(ficha: &ItemDetails) -> Option<Leitura> {
    if !matches!(ficha.condition, Condition::Intact | Condition::NoPreview) {
        return None;
    }
    let escrito = [ficha.tags.join(", "), ficha.note.clone()];
    let texto = escrito
        .iter()
        .filter(|parte| !parte.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let so_a_foto_diz = ficha.kind == FileKind::Image && texto.is_empty();
    if so_a_foto_diz && ficha.condition == Condition::Intact {
        return None;
    }
    let tem_texto_dentro = COM_TEXTO_DENTRO.contains(&ficha.format.as_str());
    Some(Leitura::Texto {
        titulo: sem_extensao(&ficha.name).to_owned(),
        texto,
        arquivo: tem_texto_dentro.then(|| ficha.original.clone()),
    })
}

fn sem_extensao(nome: &str) -> &str {
    nome.rsplit_once('.')
        .map_or(nome, |(inicio, _)| inicio)
        .trim()
}
