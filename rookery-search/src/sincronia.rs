use std::collections::BTreeSet;

use rookery_store::{Acao, Consulta, Erro, Ficha, ItemId, Leitor, Situacao, Tipo};

use crate::{Falta, Indice, Leitura, ParaLer};

const LOTE: usize = 256;
const COM_TEXTO_DENTRO: [&str; 4] = ["pdf", "txt", "md", "markdown"];

pub fn por_em_dia(leitor: &Leitor, indice: &impl Indice, desde: Option<u64>) -> Result<u64, Falta> {
    let ate = leitor.ultima_mudanca()?;
    let Some(desde) = desde else {
        ler_os_que_faltam(leitor, indice)?;
        return Ok(ate);
    };
    let mut apagados = BTreeSet::new();
    let mut novos = BTreeSet::new();
    let mut descritos = BTreeSet::new();
    for mudanca in leitor.mudancas_desde(desde)? {
        if mudanca.acao == Acao::Restaurou {
            ler_os_que_faltam(leitor, indice)?;
        }
        let Some(item) = mudanca.item else {
            continue;
        };
        match mudanca.acao {
            Acao::Apagou => {
                novos.remove(&item.bytes());
                descritos.remove(&item.bytes());
                apagados.insert(item.bytes());
            }
            Acao::Guardou | Acao::Voltou | Acao::Trocou => {
                novos.insert(item.bytes());
            }
            Acao::Mudou => {
                descritos.insert(item.bytes());
            }
            Acao::FoiParaLixeira | Acao::Organizou | Acao::Restaurou => {}
        }
    }
    let apagados: Vec<ItemId> = apagados.into_iter().map(ItemId::dos_bytes).collect();
    if !apagados.is_empty() {
        indice.esquecer(&apagados)?;
    }
    descritos.retain(|item| !novos.contains(item));
    let novos: Vec<ItemId> = novos.into_iter().map(ItemId::dos_bytes).collect();
    for lote in novos.chunks(LOTE) {
        enviar(leitor, indice, lote)?;
    }
    let descritos: Vec<ItemId> = descritos.into_iter().map(ItemId::dos_bytes).collect();
    for lote in descritos.chunks(LOTE) {
        descrever(leitor, indice, lote)?;
    }
    Ok(ate)
}

fn ler_os_que_faltam(leitor: &Leitor, indice: &impl Indice) -> Result<(), Falta> {
    let itens = leitor.identificadores(&Consulta::default())?;
    for lote in itens.chunks(LOTE) {
        enviar(leitor, indice, &indice.faltam(lote)?)?;
    }
    Ok(())
}

fn enviar(leitor: &Leitor, indice: &impl Indice, itens: &[ItemId]) -> Result<(), Falta> {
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

fn descrever(leitor: &Leitor, indice: &impl Indice, itens: &[ItemId]) -> Result<(), Falta> {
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

fn ficha(leitor: &Leitor, item: ItemId) -> Result<Option<Ficha>, Erro> {
    match leitor.ficha(item) {
        Ok(ficha) => Ok(Some(ficha)),
        Err(Erro::ItemInexistente) => Ok(None),
        Err(erro) => Err(erro),
    }
}

pub(crate) fn leituras(ficha: &Ficha) -> impl Iterator<Item = Leitura> {
    [aparencia(ficha), descricao(ficha)].into_iter().flatten()
}

fn aparencia(ficha: &Ficha) -> Option<Leitura> {
    (ficha.situacao == Situacao::Inteiro).then(|| Leitura::Imagem(ficha.original.clone()))
}

fn descricao(ficha: &Ficha) -> Option<Leitura> {
    if !matches!(ficha.situacao, Situacao::Inteiro | Situacao::SemPrevia) {
        return None;
    }
    let escrito = [ficha.etiquetas.join(", "), ficha.nota.clone()];
    let texto = escrito
        .iter()
        .filter(|parte| !parte.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let so_a_foto_diz = ficha.tipo == Tipo::Imagem && texto.is_empty();
    if so_a_foto_diz && ficha.situacao == Situacao::Inteiro {
        return None;
    }
    let tem_texto_dentro = COM_TEXTO_DENTRO.contains(&ficha.formato.as_str());
    Some(Leitura::Texto {
        titulo: sem_extensao(&ficha.nome).to_owned(),
        texto,
        arquivo: tem_texto_dentro.then(|| ficha.original.clone()),
    })
}

fn sem_extensao(nome: &str) -> &str {
    nome.rsplit_once('.')
        .map_or(nome, |(inicio, _)| inicio)
        .trim()
}
