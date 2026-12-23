CREATE TABLE biblioteca (
    id BLOB PRIMARY KEY NOT NULL
) STRICT, WITHOUT ROWID;

INSERT INTO biblioteca (id) VALUES (randomblob(16));

ALTER TABLE conteudo ADD COLUMN tipo INTEGER NOT NULL DEFAULT 0;
ALTER TABLE conteudo ADD COLUMN situacao INTEGER NOT NULL DEFAULT 0;
UPDATE conteudo SET tipo = tipo_da_extensao(extensao);
UPDATE conteudo SET situacao = CASE
    WHEN largura > 0 THEN 0
    WHEN extensao IN ('jpg', 'jpeg', 'png', 'webp', 'gif') THEN 2
    ELSE 1
END;

CREATE TABLE a_apagar (
    impressao BLOB PRIMARY KEY NOT NULL,
    extensao TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE cor (
    impressao BLOB NOT NULL REFERENCES conteudo (impressao) ON DELETE CASCADE,
    posicao INTEGER NOT NULL,
    cor INTEGER NOT NULL,
    parte INTEGER NOT NULL,
    luz INTEGER NOT NULL,
    verde_vermelho INTEGER NOT NULL,
    azul_amarelo INTEGER NOT NULL,
    PRIMARY KEY (impressao, posicao)
) STRICT, WITHOUT ROWID;

CREATE TABLE app (
    nome TEXT PRIMARY KEY NOT NULL,
    formato INTEGER NOT NULL,
    visto_em INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE item_novo (
    ordem INTEGER PRIMARY KEY AUTOINCREMENT,
    id BLOB NOT NULL UNIQUE,
    impressao BLOB NOT NULL REFERENCES conteudo (impressao),
    nome TEXT NOT NULL,
    origem TEXT NOT NULL,
    guardado_em INTEGER NOT NULL,
    lixeira_em INTEGER,
    nota TEXT NOT NULL DEFAULT '',
    avaliacao INTEGER NOT NULL DEFAULT 0,
    endereco TEXT NOT NULL DEFAULT ''
) STRICT;

INSERT INTO item_novo (ordem, id, impressao, nome, origem, guardado_em, lixeira_em)
SELECT ordem, id, impressao, nome, origem, guardado_em, lixeira_em FROM item ORDER BY ordem;

DROP TABLE item;

ALTER TABLE item_novo RENAME TO item;

CREATE INDEX item_por_impressao ON item (impressao);

CREATE INDEX item_na_lixeira ON item (lixeira_em) WHERE lixeira_em IS NOT NULL;

CREATE TABLE pasta (
    id BLOB PRIMARY KEY NOT NULL,
    mae BLOB REFERENCES pasta (id),
    nome TEXT NOT NULL,
    criada_em INTEGER NOT NULL,
    lixeira_em INTEGER
) STRICT, WITHOUT ROWID;

CREATE INDEX pasta_por_mae ON pasta (mae);

CREATE TABLE etiqueta (
    id BLOB PRIMARY KEY NOT NULL,
    chave TEXT NOT NULL UNIQUE,
    nome TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE item_pasta (
    item INTEGER NOT NULL REFERENCES item (ordem) ON DELETE CASCADE,
    pasta BLOB NOT NULL REFERENCES pasta (id) ON DELETE CASCADE,
    PRIMARY KEY (item, pasta)
) STRICT, WITHOUT ROWID;

CREATE INDEX item_pasta_por_pasta ON item_pasta (pasta, item);

CREATE TABLE item_etiqueta (
    item INTEGER NOT NULL REFERENCES item (ordem) ON DELETE CASCADE,
    etiqueta BLOB NOT NULL REFERENCES etiqueta (id) ON DELETE CASCADE,
    PRIMARY KEY (item, etiqueta)
) STRICT, WITHOUT ROWID;

CREATE INDEX item_etiqueta_por_etiqueta ON item_etiqueta (etiqueta, item);

CREATE TABLE item_versao (
    item INTEGER NOT NULL REFERENCES item (ordem) ON DELETE CASCADE,
    impressao BLOB NOT NULL REFERENCES conteudo (impressao),
    trocada_em INTEGER NOT NULL,
    PRIMARY KEY (item, impressao, trocada_em)
) STRICT, WITHOUT ROWID;

CREATE INDEX item_versao_por_impressao ON item_versao (impressao);

CREATE TABLE consulta_salva (
    id BLOB PRIMARY KEY NOT NULL,
    nome TEXT NOT NULL,
    consulta TEXT NOT NULL,
    lixeira_em INTEGER
) STRICT, WITHOUT ROWID;

CREATE TABLE uso (
    item BLOB NOT NULL,
    app TEXT NOT NULL,
    documento TEXT NOT NULL,
    PRIMARY KEY (item, app, documento)
) STRICT, WITHOUT ROWID;

CREATE INDEX uso_por_documento ON uso (app, documento);

CREATE TABLE dado (
    app TEXT NOT NULL,
    chave TEXT NOT NULL,
    valor BLOB NOT NULL,
    PRIMARY KEY (app, chave)
) STRICT, WITHOUT ROWID;

CREATE TABLE operacao (
    numero INTEGER PRIMARY KEY AUTOINCREMENT,
    app TEXT NOT NULL,
    porta INTEGER NOT NULL,
    gesto INTEGER NOT NULL,
    em INTEGER NOT NULL,
    desfeita INTEGER NOT NULL DEFAULT 0,
    mudancas BLOB
) STRICT;

CREATE INDEX operacao_por_app ON operacao (app, numero);

CREATE INDEX operacao_desfeita ON operacao (app, numero) WHERE desfeita = 1;

ALTER TABLE mudanca ADD COLUMN operacao INTEGER NOT NULL DEFAULT 0;

CREATE INDEX mudanca_por_operacao ON mudanca (operacao);

CREATE TABLE texto (
    item INTEGER PRIMARY KEY REFERENCES item (ordem) ON DELETE CASCADE,
    conteudo TEXT NOT NULL
) STRICT;

CREATE VIRTUAL TABLE busca USING fts5 (
    conteudo,
    content = 'texto',
    content_rowid = 'item',
    tokenize = 'trigram'
);

CREATE TRIGGER texto_entrou AFTER INSERT ON texto BEGIN
    INSERT INTO busca (rowid, conteudo) VALUES (new.item, new.conteudo);
END;

CREATE TRIGGER texto_saiu AFTER DELETE ON texto BEGIN
    INSERT INTO busca (busca, rowid, conteudo) VALUES ('delete', old.item, old.conteudo);
END;

CREATE TRIGGER texto_mudou AFTER UPDATE ON texto BEGIN
    INSERT INTO busca (busca, rowid, conteudo) VALUES ('delete', old.item, old.conteudo);
    INSERT INTO busca (rowid, conteudo) VALUES (new.item, new.conteudo);
END;

INSERT INTO texto (item, conteudo) SELECT ordem, simplificar(nome || char(10) || char(10)) FROM item;
