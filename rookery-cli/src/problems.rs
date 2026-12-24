use rookery_cli::{contar, tabela};
use rookery_store::{Problem, format_day};
use serde_json::{Value, json};

pub(crate) struct Especie {
    codigo: &'static str,
    um: &'static str,
    muitos: &'static str,
    conserto: &'static str,
}

const BANCO: Especie = Especie {
    codigo: "database_damaged",
    um: "banco danificado",
    muitos: "bancos danificados",
    conserto: "volta à cópia mais nova com conteúdo e recupera os arquivos que faltarem nela",
};
const RECOMECOU: Especie = Especie {
    codigo: "library_restarted",
    um: "biblioteca recomeçou vazia, e a organização antiga está em uma cópia",
    muitos: "bibliotecas recomeçaram vazias, e a organização antiga está em uma cópia",
    conserto: "volta à cópia; o banco vazio fica guardado",
};
const FORMATO: Especie = Especie {
    codigo: "old_format",
    um: "biblioteca em um formato antigo",
    muitos: "bibliotecas em um formato antigo",
    conserto: "atualiza o formato, com uma cópia antes",
};
const SUMIU: Especie = Especie {
    codigo: "file_missing",
    um: "arquivo sumiu",
    muitos: "arquivos sumiram",
    conserto: "marca os itens; só uma cópia traz o arquivo de volta",
};
const ALTERADO: Especie = Especie {
    codigo: "file_changed",
    um: "arquivo foi alterado ou está danificado",
    muitos: "arquivos foram alterados ou estão danificados",
    conserto: "marca os itens; só uma cópia traz o arquivo de volta",
};
const VOLTOU: Especie = Especie {
    codigo: "file_returned",
    um: "arquivo marcado já voltou",
    muitos: "arquivos marcados já voltaram",
    conserto: "tira a marca",
};
const SEM_REGISTRO: Especie = Especie {
    codigo: "file_unregistered",
    um: "arquivo está na pasta sem registro",
    muitos: "arquivos estão na pasta sem registro",
    conserto: "registra na pasta Recuperados",
};
const PELA_METADE: Especie = Especie {
    codigo: "partial_copy",
    um: "cópia ficou pela metade",
    muitos: "cópias ficaram pela metade",
    conserto: "apaga o pedaço; o arquivo de origem não é tocado",
};
const MINIATURAS: Especie = Especie {
    codigo: "thumbnails_damaged",
    um: "banco de miniaturas danificado",
    muitos: "bancos de miniaturas danificados",
    conserto: "refaz a partir dos arquivos",
};
const SEM_MINIATURA: Especie = Especie {
    codigo: "thumbnail_missing",
    um: "imagem está sem miniatura",
    muitos: "imagens estão sem miniatura",
    conserto: "refaz a partir dos arquivos",
};
const MINIATURA_SOLTA: Especie = Especie {
    codigo: "thumbnail_unused",
    um: "miniatura não tem dono",
    muitos: "miniaturas não têm dono",
    conserto: "apaga a miniatura",
};
const BUSCA: Especie = Especie {
    codigo: "index_outdated",
    um: "índice da pesquisa está atrasado",
    muitos: "índices da pesquisa estão atrasados",
    conserto: "refaz o índice",
};

const fn especie(problema: &Problem) -> &'static Especie {
    match problema {
        Problem::DamagedDatabase => &BANCO,
        Problem::RestartedEmpty { .. } => &RECOMECOU,
        Problem::OutdatedFormat { .. } => &FORMATO,
        Problem::MissingOriginal { .. } => &SUMIU,
        Problem::AlteredOriginal { .. } => &ALTERADO,
        Problem::ReturnedOriginal { .. } => &VOLTOU,
        Problem::UnregisteredFile { .. } => &SEM_REGISTRO,
        Problem::AbandonedImport { .. } => &PELA_METADE,
        Problem::DamagedThumbnails => &MINIATURAS,
        Problem::MissingThumbnail { .. } => &SEM_MINIATURA,
        Problem::OrphanThumbnail { .. } => &MINIATURA_SOLTA,
        Problem::StaleTextIndex => &BUSCA,
    }
}

pub(crate) struct Grupo {
    especie: &'static Especie,
    pub quantos: usize,
}

pub(crate) fn agrupar<'a>(problemas: impl IntoIterator<Item = &'a Problem>) -> Vec<Grupo> {
    let mut grupos: Vec<Grupo> = Vec::new();
    for problema in problemas {
        let especie = especie(problema);
        match grupos
            .iter_mut()
            .find(|grupo| grupo.especie.codigo == especie.codigo)
        {
            Some(grupo) => grupo.quantos += 1,
            None => grupos.push(Grupo {
                especie,
                quantos: 1,
            }),
        }
    }
    grupos
}

pub(crate) fn escrever(grupos: &[Grupo]) -> String {
    let frases: Vec<(String, String)> = grupos
        .iter()
        .map(|grupo| {
            let frase = contar(grupo.quantos, grupo.especie.um, grupo.especie.muitos);
            (frase, grupo.especie.conserto.to_owned())
        })
        .collect();
    let linhas: Vec<(&str, String)> = frases
        .iter()
        .map(|(frase, conserto)| (frase.as_str(), conserto.clone()))
        .collect();
    tabela(&linhas)
}

pub(crate) fn em_json(grupos: &[Grupo]) -> Value {
    grupos
        .iter()
        .map(|grupo| json!({ "code": grupo.especie.codigo, "count": grupo.quantos }))
        .collect()
}

pub(crate) fn um_a_um(problemas: &[Problem]) -> Value {
    problemas
        .iter()
        .map(|problema| {
            let mut escrito = json!({
                "code": especie(problema).codigo,
                "repairable": problema.is_repairable(),
            });
            match problema {
                Problem::MissingOriginal {
                    fingerprint: impressao,
                    items: itens,
                    ..
                }
                | Problem::AlteredOriginal {
                    fingerprint: impressao,
                    items: itens,
                    ..
                } => {
                    escrito["fingerprint"] = json!(impressao.to_string());
                    escrito["items"] = json!(itens);
                }
                Problem::ReturnedOriginal {
                    fingerprint: impressao,
                }
                | Problem::MissingThumbnail {
                    fingerprint: impressao,
                }
                | Problem::OrphanThumbnail {
                    fingerprint: impressao,
                } => {
                    escrito["fingerprint"] = json!(impressao.to_string());
                }
                Problem::UnregisteredFile {
                    path: caminho,
                    bytes,
                } => {
                    escrito["path"] = json!(caminho);
                    escrito["bytes"] = json!(bytes);
                }
                Problem::AbandonedImport { path: caminho } => {
                    escrito["path"] = json!(caminho);
                }
                Problem::RestartedEmpty { backup: copia } => {
                    escrito["path"] = json!(copia.path);
                    escrito["date"] = json!(format_day(copia.created_at).ok());
                    escrito["items"] = json!(copia.items);
                }
                Problem::OutdatedFormat { version: versao } => {
                    escrito["format"] = json!(versao);
                }
                Problem::DamagedDatabase | Problem::DamagedThumbnails | Problem::StaleTextIndex => {
                }
            }
            escrito
        })
        .collect()
}
