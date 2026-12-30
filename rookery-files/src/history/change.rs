use std::fmt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Revision;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct ChangeId(Uuid);

impl ChangeId {
    pub(super) fn new() -> Self {
        Self(Uuid::now_v7())
    }
}

impl fmt::Display for ChangeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl From<ChangeId> for String {
    fn from(id: ChangeId) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for ChangeId {
    type Error = uuid::Error;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse().map(Self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: ChangeId,
    pub at: i64,
    pub author: Option<String>,
    pub path: PathBuf,
    pub kind: ChangeKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Created {
        after: Revision,
    },
    Written {
        before: Revision,
        after: Revision,
    },
    Renamed {
        from: PathBuf,
        content: Option<Revision>,
    },
    Restored {
        from: ChangeId,
        content: Option<Revision>,
    },
    Deleted {
        before: Revision,
    },
}

impl ChangeKind {
    pub(super) fn content_after(&self) -> Option<Revision> {
        match *self {
            Self::Created { after } | Self::Written { after, .. } => Some(after),
            Self::Renamed { content, .. } | Self::Restored { content, .. } => content,
            Self::Deleted { .. } => None,
        }
    }

    pub(super) fn revisions(&self) -> impl Iterator<Item = Revision> {
        let (first, second) = match *self {
            Self::Created { after } => (Some(after), None),
            Self::Written { before, after } => (Some(before), Some(after)),
            Self::Deleted { before } => (Some(before), None),
            Self::Renamed { content, .. } | Self::Restored { content, .. } => (content, None),
        };
        first.into_iter().chain(second)
    }
}

pub(super) fn milliseconds_since_1970(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or_default()
}
