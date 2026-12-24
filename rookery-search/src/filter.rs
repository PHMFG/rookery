use rookery_store::{Error, Folder, FolderId, Period, Place, Rating, Rule, fold_text};

use crate::vocabulary::{bytes, color, kind};

const FOLDER_SEPARATOR: char = '/';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FilterKey {
    Kind,
    Format,
    Tag,
    Folder,
    Color,
    Rating,
    Larger,
    Smaller,
    Since,
    Until,
    Day,
    Without,
    In,
}

const KEYS: [(FilterKey, &[&str]); 13] = [
    (FilterKey::Kind, &["tipo", "type"]),
    (FilterKey::Format, &["formato", "format", "ext"]),
    (FilterKey::Tag, &["tag", "etiqueta"]),
    (FilterKey::Folder, &["pasta", "folder"]),
    (FilterKey::Color, &["cor", "color"]),
    (
        FilterKey::Rating,
        &["avaliacao", "estrelas", "rating", "stars"],
    ),
    (FilterKey::Larger, &["maior", "larger"]),
    (FilterKey::Smaller, &["menor", "smaller"]),
    (FilterKey::Since, &["desde", "since"]),
    (FilterKey::Until, &["ate", "until"]),
    (FilterKey::Day, &["dia", "data", "date"]),
    (FilterKey::Without, &["sem", "without"]),
    (FilterKey::In, &["em", "in"]),
];

pub(crate) enum Understood {
    Rules(Vec<Rule>),
    Place(Place),
    Unknown(&'static str),
}

impl FilterKey {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let name = fold_text(name);
        KEYS.iter()
            .find(|(_, names)| names.contains(&name.as_str()))
            .map(|(key, _)| *key)
    }

    pub(crate) fn interpret(self, value: &str, folders: &[Folder]) -> Result<Understood, Error> {
        let folded = fold_text(value);
        let rule = match self {
            Self::Kind => kind(&folded).map(Rule::FileKind),
            Self::Format => (!folded.is_empty()).then_some(Rule::Format(folded)),
            Self::Tag => (!folded.is_empty()).then(|| Rule::TagIgnoringAccents(value.to_owned())),
            Self::Folder => find_folder(&folded, folders).map(Rule::Folder),
            Self::Color => color(&folded).map(Rule::NearColor),
            Self::Rating => folded
                .parse()
                .ok()
                .and_then(Rating::new)
                .map(Rule::MinRating),
            Self::Larger => bytes(&folded).map(Rule::BytesAtLeast),
            Self::Smaller => bytes(&folded).map(Rule::BytesAtMost),
            Self::Since => Period::parse(&folded)?.map(|day| Rule::AddedSince(day.start)),
            Self::Until => Period::parse(&folded)?.map(|day| Rule::AddedUntil(day.end)),
            Self::Day => {
                return Ok(Period::parse(&folded)?.map_or(
                    Understood::Unknown(self.hint()),
                    |day| {
                        Understood::Rules(vec![
                            Rule::AddedSince(day.start),
                            Rule::AddedUntil(day.end),
                        ])
                    },
                ));
            }
            Self::Without => match folded.as_str() {
                "etiqueta" | "etiquetas" | "tag" | "tags" => Some(Rule::Untagged),
                "pasta" | "pastas" | "folder" | "folders" => Some(Rule::Unfiled),
                _ => None,
            },
            Self::In => {
                return Ok(match folded.as_str() {
                    "lixeira" | "trash" => Understood::Place(Place::Trash),
                    _ => Understood::Unknown(self.hint()),
                });
            }
        };
        Ok(rule.map_or(Understood::Unknown(self.hint()), |rule| {
            Understood::Rules(vec![rule])
        }))
    }

    const fn hint(self) -> &'static str {
        match self {
            Self::Kind => "use imagem, vídeo, áudio, fonte, 3d, documento ou outro",
            Self::Format => "escreva a extensão, como formato:png",
            Self::Tag => "escreva a etiqueta, como tag:rua",
            Self::Folder => "essa pasta não existe na biblioteca",
            Self::Color => "use o nome de uma cor ou um código, como cor:azul ou cor:#3366ff",
            Self::Rating => "use um número de 1 a 5",
            Self::Larger | Self::Smaller => "escreva um tamanho, como 2mb",
            Self::Since | Self::Until | Self::Day => "use hoje, ontem, 2026, 2026-12 ou 2026-12-22",
            Self::Without => "use sem:etiqueta ou sem:pasta",
            Self::In => "use em:lixeira",
        }
    }
}

fn find_folder(typed: &str, folders: &[Folder]) -> Option<FolderId> {
    let typed = typed.trim();
    folders
        .iter()
        .filter(|folder| matches_path(folder, typed, folders, folders.len()))
        .min_by_key(|folder| fold_text(&folder.name) != typed)
        .map(|folder| folder.id)
}

fn matches_path(folder: &Folder, typed: &str, folders: &[Folder], depth: usize) -> bool {
    let name = fold_text(&folder.name);
    if name == typed {
        return !name.is_empty();
    }
    let Some(parent_path) = typed
        .strip_suffix(name.as_str())
        .map(str::trim_end)
        .and_then(|parent_path| parent_path.strip_suffix(FOLDER_SEPARATOR))
    else {
        return false;
    };
    depth > 0
        && folders
            .iter()
            .find(|other| Some(other.id) == folder.parent)
            .is_some_and(|parent| matches_path(parent, parent_path.trim(), folders, depth - 1))
}
