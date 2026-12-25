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
    (FilterKey::Kind, &["type"]),
    (FilterKey::Format, &["format", "ext"]),
    (FilterKey::Tag, &["tag"]),
    (FilterKey::Folder, &["folder"]),
    (FilterKey::Color, &["color"]),
    (FilterKey::Rating, &["rating", "stars"]),
    (FilterKey::Larger, &["larger"]),
    (FilterKey::Smaller, &["smaller"]),
    (FilterKey::Since, &["since"]),
    (FilterKey::Until, &["until"]),
    (FilterKey::Day, &["date"]),
    (FilterKey::Without, &["without"]),
    (FilterKey::In, &["in"]),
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
                "tag" | "tags" => Some(Rule::Untagged),
                "folder" | "folders" => Some(Rule::Unfiled),
                _ => None,
            },
            Self::In => {
                return Ok(match folded.as_str() {
                    "trash" => Understood::Place(Place::Trash),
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
            Self::Kind => "use image, video, audio, font, 3d, document, or other",
            Self::Format => "type the extension, as in format:png",
            Self::Tag => "type the tag, as in tag:street",
            Self::Folder => "that folder does not exist in the library",
            Self::Color => "use a color name or a code, as in color:blue or color:#3366ff",
            Self::Rating => "use a number from 1 to 5",
            Self::Larger | Self::Smaller => "type a size, as in 2mb",
            Self::Since | Self::Until | Self::Day => {
                "use today, yesterday, 2026, 2026-12, or 2026-12-22"
            }
            Self::Without => "use without:tag or without:folder",
            Self::In => "use in:trash",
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
