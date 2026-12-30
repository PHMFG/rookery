use std::path::{Path, PathBuf};

use super::change::{Change, ChangeKind};
use crate::Revision;

pub(super) fn of<'a>(changes: &'a [Change], path: &Path) -> Vec<&'a Change> {
    let mut name = path.to_owned();
    let mut past = Vec::new();
    let mut left_from = None;
    for change in changes.iter().rev() {
        if left_from.is_some_and(|id| id != change.id) {
            continue;
        }
        left_from = None;
        let Ok(rest) = name.strip_prefix(&change.path) else {
            if is_where_another_one_left(change, &name) {
                break;
            }
            continue;
        };
        past.push(change);
        match &change.kind {
            ChangeKind::Created { .. } => break,
            ChangeKind::Renamed { from, .. } => name = join(from, rest),
            ChangeKind::Restored { from, .. } => left_from = Some(*from),
            ChangeKind::Written { .. }
            | ChangeKind::MovedToTrash { .. }
            | ChangeKind::Deleted { .. } => {}
        }
    }
    past
}

pub(super) fn last_content(changes: &[Change], path: &Path) -> Option<Revision> {
    of(changes, path)
        .into_iter()
        .take_while(|change| {
            !matches!(
                change.kind,
                ChangeKind::MovedToTrash { .. } | ChangeKind::Deleted { .. }
            )
        })
        .find_map(|change| change.kind.content_after())
}

fn is_where_another_one_left(change: &Change, name: &Path) -> bool {
    matches!(&change.kind, ChangeKind::Renamed { from, .. } if name.starts_with(from))
}

fn join(folder: &Path, rest: &Path) -> PathBuf {
    match rest.as_os_str().is_empty() {
        true => folder.to_owned(),
        false => folder.join(rest),
    }
}
