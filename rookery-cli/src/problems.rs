use rookery_cli::{pluralize, table};
use rookery_store::{Problem, format_day};
use serde_json::{Value, json};

const MOST_LISTED: usize = 10;

pub(crate) struct ProblemKind {
    code: &'static str,
    one: &'static str,
    many: &'static str,
    repair: &'static str,
}

const DATABASE: ProblemKind = ProblemKind {
    code: "database_damaged",
    one: "damaged database",
    many: "damaged databases",
    repair: "goes back to the newest backup with content and recovers the files missing from it",
};
const RESTARTED: ProblemKind = ProblemKind {
    code: "library_restarted",
    one: "library started over empty, and the old organization is in a backup",
    many: "libraries started over empty, and the old organization is in a backup",
    repair: "goes back to the backup; the empty database is kept",
};
const OLD_FORMAT: ProblemKind = ProblemKind {
    code: "old_format",
    one: "library in an old format",
    many: "libraries in an old format",
    repair: "updates the format, with a backup first",
};
const MISSING: ProblemKind = ProblemKind {
    code: "file_missing",
    one: "file is missing",
    many: "files are missing",
    repair: "marks the items; only a backup brings the file back",
};
const ALTERED: ProblemKind = ProblemKind {
    code: "file_changed",
    one: "file was changed or is damaged",
    many: "files were changed or are damaged",
    repair: "marks the items; only a backup brings the file back",
};
const UNREADABLE: ProblemKind = ProblemKind {
    code: "file_unreadable",
    one: "file could not be read now",
    many: "files could not be read now",
    repair: "marks nothing, because the file may be fine",
};
const RETURNED: ProblemKind = ProblemKind {
    code: "file_returned",
    one: "marked file is back",
    many: "marked files are back",
    repair: "removes the mark",
};
const UNREGISTERED: ProblemKind = ProblemKind {
    code: "file_unregistered",
    one: "file is in the folder but not in the library",
    many: "files are in the folder but not in the library",
    repair: "adds to the Recovered folder",
};
const PARTIAL: ProblemKind = ProblemKind {
    code: "partial_copy",
    one: "copy was left half done",
    many: "copies were left half done",
    repair: "deletes the partial copy; the source file is not touched",
};
const THUMBNAILS: ProblemKind = ProblemKind {
    code: "thumbnails_damaged",
    one: "damaged thumbnail database",
    many: "damaged thumbnail databases",
    repair: "rebuilds from the files",
};
const MISSING_THUMBNAIL: ProblemKind = ProblemKind {
    code: "thumbnail_missing",
    one: "image has no thumbnail",
    many: "images have no thumbnail",
    repair: "rebuilds from the files",
};
const UNUSED_THUMBNAIL: ProblemKind = ProblemKind {
    code: "thumbnail_unused",
    one: "thumbnail belongs to no item",
    many: "thumbnails belong to no item",
    repair: "deletes the thumbnail",
};
const STALE_INDEX: ProblemKind = ProblemKind {
    code: "index_outdated",
    one: "search index is out of date",
    many: "search indexes are out of date",
    repair: "rebuilds the index",
};

const fn problem_kind(problem: &Problem) -> &'static ProblemKind {
    match problem {
        Problem::DamagedDatabase => &DATABASE,
        Problem::RestartedEmpty { .. } => &RESTARTED,
        Problem::OutdatedFormat { .. } => &OLD_FORMAT,
        Problem::MissingOriginal { .. } => &MISSING,
        Problem::AlteredOriginal { .. } => &ALTERED,
        Problem::UnreadableOriginal { .. } => &UNREADABLE,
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

pub(crate) fn explain_unreadable(problems: &[Problem]) -> Option<String> {
    let files: Vec<String> = problems
        .iter()
        .filter_map(|problem| match problem {
            Problem::UnreadableOriginal { path, reason, .. } => {
                Some(format!("{}: {reason}", path.display()))
            }
            _ => None,
        })
        .collect();
    (!files.is_empty()).then(|| {
        format!(
            "Could not read now:\n\n{}\n\nMake sure that the disk is connected and that you have permission, and check again",
            list_first(&files)
        )
    })
}

fn list_first(files: &[String]) -> String {
    let listed = files.get(..MOST_LISTED).unwrap_or(files);
    let others = files.len() - listed.len();
    if others == 0 {
        listed.join("\n")
    } else {
        format!(
            "{}\nand {others} more, all of them in --json",
            listed.join("\n")
        )
    }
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
                Problem::UnreadableOriginal {
                    fingerprint,
                    items,
                    path,
                    reason,
                } => {
                    entry["fingerprint"] = json!(fingerprint.to_string());
                    entry["items"] = json!(items);
                    entry["path"] = json!(path);
                    entry["reason"] = json!(reason);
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

#[cfg(test)]
mod tests {
    use super::{MOST_LISTED, list_first};

    #[test]
    fn a_long_list_is_cut_and_says_how_many_are_left() {
        let files = vec!["a.jpg: denied".to_owned(); MOST_LISTED + 3];
        let whole = list_first(&files[..MOST_LISTED]);
        assert_eq!(whole.lines().count(), MOST_LISTED);
        let cut = list_first(&files);
        assert_eq!(cut.matches("denied").count(), MOST_LISTED);
        assert!(cut.contains("and 3 more"), "{cut}");
    }
}
