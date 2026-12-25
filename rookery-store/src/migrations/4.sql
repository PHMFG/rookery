CREATE TABLE version (
    current INTEGER NOT NULL,
    minimum INTEGER NOT NULL
) STRICT;

CREATE TABLE versao (
    atual INTEGER NOT NULL,
    minima INTEGER NOT NULL
) STRICT;

INSERT INTO versao (atual, minima) VALUES (4, 4);

CREATE TABLE library (
    id BLOB PRIMARY KEY NOT NULL
) STRICT, WITHOUT ROWID;

INSERT INTO library (id) VALUES (randomblob(16));

CREATE TABLE content (
    fingerprint BLOB PRIMARY KEY NOT NULL,
    extension TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    color INTEGER NOT NULL,
    kind INTEGER NOT NULL,
    condition INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE to_delete (
    fingerprint BLOB PRIMARY KEY NOT NULL,
    extension TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE color (
    fingerprint BLOB NOT NULL REFERENCES content (fingerprint) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    color INTEGER NOT NULL,
    share INTEGER NOT NULL,
    lightness INTEGER NOT NULL,
    green_red INTEGER NOT NULL,
    blue_yellow INTEGER NOT NULL,
    PRIMARY KEY (fingerprint, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE app (
    name TEXT PRIMARY KEY NOT NULL,
    format INTEGER NOT NULL,
    seen_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE item (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id BLOB NOT NULL UNIQUE,
    fingerprint BLOB NOT NULL REFERENCES content (fingerprint),
    name TEXT NOT NULL,
    origin TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    trashed_at INTEGER,
    note TEXT NOT NULL DEFAULT '',
    rating INTEGER NOT NULL DEFAULT 0,
    source_url TEXT NOT NULL DEFAULT ''
) STRICT;

CREATE INDEX item_by_fingerprint ON item (fingerprint);

CREATE INDEX item_in_trash ON item (trashed_at) WHERE trashed_at IS NOT NULL;

CREATE TABLE folder (
    id BLOB PRIMARY KEY NOT NULL,
    parent BLOB REFERENCES folder (id),
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    trashed_at INTEGER
) STRICT, WITHOUT ROWID;

CREATE INDEX folder_by_parent ON folder (parent);

CREATE TABLE tag (
    id BLOB PRIMARY KEY NOT NULL,
    key TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE item_folder (
    item INTEGER NOT NULL REFERENCES item (sequence) ON DELETE CASCADE,
    folder BLOB NOT NULL REFERENCES folder (id) ON DELETE CASCADE,
    PRIMARY KEY (item, folder)
) STRICT, WITHOUT ROWID;

CREATE INDEX item_folder_by_folder ON item_folder (folder, item);

CREATE TABLE item_tag (
    item INTEGER NOT NULL REFERENCES item (sequence) ON DELETE CASCADE,
    tag BLOB NOT NULL REFERENCES tag (id) ON DELETE CASCADE,
    PRIMARY KEY (item, tag)
) STRICT, WITHOUT ROWID;

CREATE INDEX item_tag_by_tag ON item_tag (tag, item);

CREATE TABLE item_version (
    item INTEGER NOT NULL REFERENCES item (sequence) ON DELETE CASCADE,
    fingerprint BLOB NOT NULL REFERENCES content (fingerprint),
    replaced_at INTEGER NOT NULL,
    PRIMARY KEY (item, fingerprint, replaced_at)
) STRICT, WITHOUT ROWID;

CREATE INDEX item_version_by_fingerprint ON item_version (fingerprint);

CREATE TABLE saved_query (
    id BLOB PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    query TEXT NOT NULL,
    trashed_at INTEGER
) STRICT, WITHOUT ROWID;

CREATE TABLE usage (
    item BLOB NOT NULL,
    app TEXT NOT NULL,
    document TEXT NOT NULL,
    PRIMARY KEY (item, app, document)
) STRICT, WITHOUT ROWID;

CREATE INDEX usage_by_document ON usage (app, document);

CREATE TABLE app_data (
    app TEXT NOT NULL,
    key TEXT NOT NULL,
    value BLOB NOT NULL,
    PRIMARY KEY (app, key)
) STRICT, WITHOUT ROWID;

CREATE TABLE operation (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    channel INTEGER NOT NULL,
    kind INTEGER NOT NULL,
    at INTEGER NOT NULL,
    undone INTEGER NOT NULL DEFAULT 0,
    changes BLOB
) STRICT;

CREATE INDEX operation_by_app ON operation (app, number);

CREATE INDEX operation_undone ON operation (app, number) WHERE undone = 1;

CREATE TABLE change (
    number INTEGER PRIMARY KEY AUTOINCREMENT,
    item BLOB NOT NULL,
    kind INTEGER NOT NULL,
    at INTEGER NOT NULL,
    operation INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX change_by_operation ON change (operation);

CREATE TABLE search_text (
    item INTEGER PRIMARY KEY REFERENCES item (sequence) ON DELETE CASCADE,
    content TEXT NOT NULL
) STRICT;

CREATE VIRTUAL TABLE search_index USING fts5 (
    content,
    content = 'search_text',
    content_rowid = 'item',
    tokenize = 'trigram'
);

CREATE TRIGGER search_text_added AFTER INSERT ON search_text BEGIN
    INSERT INTO search_index (rowid, content) VALUES (new.item, new.content);
END;

CREATE TRIGGER search_text_removed AFTER DELETE ON search_text BEGIN
    INSERT INTO search_index (search_index, rowid, content) VALUES ('delete', old.item, old.content);
END;

CREATE TRIGGER search_text_changed AFTER UPDATE ON search_text BEGIN
    INSERT INTO search_index (search_index, rowid, content) VALUES ('delete', old.item, old.content);
    INSERT INTO search_index (rowid, content) VALUES (new.item, new.content);
END;

CREATE TABLE annotation (
    id BLOB PRIMARY KEY NOT NULL,
    item INTEGER NOT NULL REFERENCES item (sequence) ON DELETE CASCADE,
    x INTEGER NOT NULL CHECK (x BETWEEN 0 AND 1000000),
    y INTEGER NOT NULL CHECK (y BETWEEN 0 AND 1000000),
    text TEXT NOT NULL,
    folded TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX annotation_by_item ON annotation (item);
