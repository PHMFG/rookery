use std::collections::BTreeSet;

use rookery_store::{Acao, Consulta, Erro, Ficha, ItemId, Leitor, Situacao, Tipo};

use crate::{Falta, Indice, Leitura, ParaLer};

const LOTE: usize = 256;

pub fn por_em_dia(leitor: &Leitor, indice: &impl Indice, desde: Option<u64>) -> Result<u64, Falta> {
    let ate = leitor.ultima_mudanca()?;
    let Some(desde) = desde else {
        ler_os_que_faltam(leitor, indice)?;
        return Ok(ate);
    };
    let mut apagados = BTreeSet::new();
    let mut novos = BTreeSet::new();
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
                apagados.insert(item.bytes());
            }
            Acao::Guardou | Acao::Voltou | Acao::Trocou => {
                novos.insert(item.bytes());
            }
            Acao::Mudou if le_o_texto(leitor, item)? => {
                novos.insert(item.bytes());
            }
            Acao::Mudou | Acao::FoiParaLixeira | Acao::Organizou | Acao::Restaurou => {}
        }
    }
    let apagados: Vec<ItemId> = apagados.into_iter().map(ItemId::dos_bytes).collect();
    if !apagados.is_empty() {
        indice.esquecer(&apagados)?;
    }
    let novos: Vec<ItemId> = novos.into_iter().map(ItemId::dos_bytes).collect();
    for lote in novos.chunks(LOTE) {
        enviar(leitor, indice, lote)?;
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
            lote.extend(leitura(&ficha).map(|leitura| ParaLer {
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

fn ficha(leitor: &Leitor, item: ItemId) -> Result<Option<Ficha>, Erro> {
    match leitor.ficha(item) {
        Ok(ficha) => Ok(Some(ficha)),
        Err(Erro::ItemInexistente) => Ok(None),
        Err(erro) => Err(erro),
    }
}

fn le_o_texto(leitor: &Leitor, item: ItemId) -> Result<bool, Erro> {
    Ok(ficha(leitor, item)?.is_some_and(|ficha| !e_imagem_legivel(&ficha)))
}

fn e_imagem_legivel(ficha: &Ficha) -> bool {
    ficha.tipo == Tipo::Imagem && ficha.situacao == Situacao::Inteiro
}

pub(crate) fn leitura(ficha: &Ficha) -> Option<Leitura> {
    match ficha.situacao {
        Situacao::Inteiro if ficha.tipo == Tipo::Imagem => {
            Some(Leitura::Imagem(ficha.original.clone()))
        }
        Situacao::Inteiro | Situacao::SemPrevia => {
            let texto = [ficha.etiquetas.join(", "), ficha.nota.clone()];
            Some(Leitura::Texto {
                titulo: sem_extensao(&ficha.nome).to_owned(),
                texto: texto
                    .iter()
                    .filter(|parte| !parte.is_empty())
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("\n"),
            })
        }
        Situacao::Danificado | Situacao::Sumiu | Situacao::Alterado => None,
    }
}

fn sem_extensao(nome: &str) -> &str {
    nome.rsplit_once('.')
        .map_or(nome, |(inicio, _)| inicio)
        .trim()
}
