CREATE TABLE version (
    current INTEGER NOT NULL,
    minimum INTEGER NOT NULL
) STRICT;

CREATE TABLE content (
    fingerprint BLOB PRIMARY KEY NOT NULL,
    extension TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    color INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE item (
    sequence INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    fingerprint BLOB NOT NULL REFERENCES content (fingerprint),
    name TEXT NOT NULL,
    origin TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    trashed_at INTEGER
) STRICT;

CREATE INDEX item_by_fingerprint ON item (fingerprint);

CREATE INDEX item_in_trash ON item (trashed_at) WHERE trashed_at IS NOT NULL;

CREATE TABLE change (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    item BLOB NOT NULL,
    kind INTEGER NOT NULL,
    at INTEGER NOT NULL
) STRICT;
