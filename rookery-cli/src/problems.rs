use rookery_cli::{pluralize, table};
use rookery_store::{Problem, format_day};
use serde_json::{Value, json};

pub(crate) struct ProblemKind {
    code: &'static str,
    one: &'static str,
    many: &'static str,
    repair: &'static str,
}

const DATABASE: ProblemKind = ProblemKind {
    code: "database_damaged",
    one: "banco danificado",
    many: "bancos danificados",
    repair: "volta à cópia mais nova com conteúdo e recupera os arquivos que faltarem nela",
};
const RESTARTED: ProblemKind = ProblemKind {
    code: "library_restarted",
    one: "biblioteca recomeçou vazia, e a organização antiga está em uma cópia",
    many: "bibliotecas recomeçaram vazias, e a organização antiga está em uma cópia",
    repair: "volta à cópia; o banco vazio fica guardado",
};
const OLD_FORMAT: ProblemKind = ProblemKind {
    code: "old_format",
    one: "biblioteca em um formato antigo",
    many: "bibliotecas em um formato antigo",
    repair: "atualiza o formato, com uma cópia antes",
};
const MISSING: ProblemKind = ProblemKind {
    code: "file_missing",
    one: "arquivo sumiu",
    many: "arquivos sumiram",
    repair: "marca os itens; só uma cópia traz o arquivo de volta",
};
const ALTERED: ProblemKind = ProblemKind {
    code: "file_changed",
    one: "arquivo foi alterado ou está danificado",
    many: "arquivos foram alterados ou estão danificados",
    repair: "marca os itens; só uma cópia traz o arquivo de volta",
};
const RETURNED: ProblemKind = ProblemKind {
    code: "file_returned",
    one: "arquivo marcado já voltou",
    many: "arquivos marcados já voltaram",
    repair: "tira a marca",
};
const UNREGISTERED: ProblemKind = ProblemKind {
    code: "file_unregistered",
    one: "arquivo está na pasta sem registro",
    many: "arquivos estão na pasta sem registro",
    repair: "registra na pasta Recuperados",
};
const PARTIAL: ProblemKind = ProblemKind {
    code: "partial_copy",
    one: "cópia ficou pela metade",
    many: "cópias ficaram pela metade",
    repair: "apaga o pedaço; o arquivo de origem não é tocado",
};
const THUMBNAILS: ProblemKind = ProblemKind {
    code: "thumbnails_damaged",
    one: "banco de miniaturas danificado",
    many: "bancos de miniaturas danificados",
    repair: "refaz a partir dos arquivos",
};
const MISSING_THUMBNAIL: ProblemKind = ProblemKind {
    code: "thumbnail_missing",
    one: "imagem está sem miniatura",
    many: "imagens estão sem miniatura",
    repair: "refaz a partir dos arquivos",
};
const UNUSED_THUMBNAIL: ProblemKind = ProblemKind {
    code: "thumbnail_unused",
    one: "miniatura não tem dono",
    many: "miniaturas não têm dono",
    repair: "apaga a miniatura",
};
const STALE_INDEX: ProblemKind = ProblemKind {
    code: "index_outdated",
    one: "índice da pesquisa está atrasado",
    many: "índices da pesquisa estão atrasados",
    repair: "refaz o índice",
};

const fn problem_kind(problem: &Problem) -> &'static ProblemKind {
    match problem {
        Problem::DamagedDatabase => &DATABASE,
        Problem::RestartedEmpty { .. } => &RESTARTED,
        Problem::OutdatedFormat { .. } => &OLD_FORMAT,
        Problem::MissingOriginal { .. } => &MISSING,
        Problem::AlteredOriginal { .. } => &ALTERED,
        Problem::ReturnedOriginal { .. } => &RETURNED,
        Problem::UnregisteredFile { .. } => &UNREGISTERED,
        Problem::AbandonedImport { .. } => &PARTIAL,
        Problem::DamagedThumbnails => &THUMBNAILS,
        Problem::MissingThumbnail { .. } => &MISSING_THUMBNAIL,
        Problem::OrphanThumbnail { .. } => &UNUSED_THUMBNAIL,
        Problem::StaleTextIndex => &STALE_INDEX,
    }
}

pub(crate) struct Group {
    problem_kind: &'static ProblemKind,
    pub count: usize,
}

pub(crate) fn group<'a>(problems: impl IntoIterator<Item = &'a Problem>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for problem in problems {
        let problem_kind = problem_kind(problem);
        match groups
            .iter_mut()
            .find(|group| group.problem_kind.code == problem_kind.code)
        {
            Some(group) => group.count += 1,
            None => groups.push(Group {
                problem_kind,
                count: 1,
            }),
        }
    }
    groups
}

pub(crate) fn format_groups(groups: &[Group]) -> String {
    let phrases: Vec<(String, String)> = groups
        .iter()
        .map(|group| {
            let phrase = pluralize(group.count, group.problem_kind.one, group.problem_kind.many);
            (phrase, group.problem_kind.repair.to_owned())
        })
        .collect();
    let rows: Vec<(&str, String)> = phrases
        .iter()
        .map(|(phrase, repair)| (phrase.as_str(), repair.clone()))
        .collect();
    table(&rows)
}

pub(crate) fn to_json(groups: &[Group]) -> Value {
    groups
        .iter()
        .map(|group| json!({ "code": group.problem_kind.code, "count": group.count }))
        .collect()
}

pub(crate) fn each_to_json(problems: &[Problem]) -> Value {
    problems
        .iter()
        .map(|problem| {
            let mut entry = json!({
                "code": problem_kind(problem).code,
                "repairable": problem.is_repairable(),
            });
            match problem {
                Problem::MissingOriginal {
                    fingerprint, items, ..
                }
                | Problem::AlteredOriginal {
                    fingerprint, items, ..
                } => {
                    entry["fingerprint"] = json!(fingerprint.to_string());
                    entry["items"] = json!(items);
                }
                Problem::ReturnedOriginal { fingerprint }
                | Problem::MissingThumbnail { fingerprint }
                | Problem::OrphanThumbnail { fingerprint } => {
                    entry["fingerprint"] = json!(fingerprint.to_string());
                }
                Problem::UnregisteredFile { path, bytes } => {
                    entry["path"] = json!(path);
                    entry["bytes"] = json!(bytes);
                }
                Problem::AbandonedImport { path } => {
                    entry["path"] = json!(path);
                }
                Problem::RestartedEmpty { backup } => {
                    entry["path"] = json!(backup.path);
                    entry["date"] = json!(format_day(backup.created_at).ok());
                    entry["items"] = json!(backup.items);
                }
                Problem::OutdatedFormat { version } => {
                    entry["format"] = json!(version);
                }
                Problem::DamagedDatabase | Problem::DamagedThumbnails | Problem::StaleTextIndex => {
                }
            }
            entry
        })
        .collect()
}
