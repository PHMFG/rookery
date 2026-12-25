CREATE TABLE library (
    id BLOB PRIMARY KEY NOT NULL
) STRICT, WITHOUT ROWID;

INSERT INTO library (id) VALUES (randomblob(16));

ALTER TABLE content ADD COLUMN kind INTEGER NOT NULL DEFAULT 0;
ALTER TABLE content ADD COLUMN condition INTEGER NOT NULL DEFAULT 0;
UPDATE content SET kind = kind_from_extension(extension);
UPDATE content SET condition = CASE
    WHEN width > 0 THEN 0
    WHEN extension IN ('jpg', 'jpeg', 'png', 'webp', 'gif') THEN 2
    ELSE 1
END;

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

CREATE TABLE item_novo (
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

INSERT INTO item_novo (sequence, id, fingerprint, name, origin, added_at, trashed_at)
SELECT sequence, id, fingerprint, name, origin, added_at, trashed_at FROM item ORDER BY sequence;

DROP TABLE item;

ALTER TABLE item_novo RENAME TO item;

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

ALTER TABLE change ADD COLUMN operation INTEGER NOT NULL DEFAULT 0;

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

INSERT INTO search_text (item, content) SELECT sequence, fold_text(name || char(10) || char(10)) FROM item;
