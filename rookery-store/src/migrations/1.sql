CREATE TABLE versao (
    atual INTEGER NOT NULL,
    minima INTEGER NOT NULL
) STRICT;

CREATE TABLE conteudo (
    impressao BLOB PRIMARY KEY NOT NULL,
    extensao TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    largura INTEGER NOT NULL,
    altura INTEGER NOT NULL,
    cor INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE item (
    ordem INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    impressao BLOB NOT NULL REFERENCES conteudo (impressao),
    nome TEXT NOT NULL,
    origem TEXT NOT NULL,
    guardado_em INTEGER NOT NULL,
    lixeira_em INTEGER
) STRICT;

CREATE INDEX item_por_impressao ON item (impressao);

CREATE INDEX item_na_lixeira ON item (lixeira_em) WHERE lixeira_em IS NOT NULL;

CREATE TABLE mudanca (
    numero INTEGER PRIMARY KEY AUTOINCREMENT,
    item BLOB NOT NULL,
    acao INTEGER NOT NULL,
    em INTEGER NOT NULL
) STRICT;
