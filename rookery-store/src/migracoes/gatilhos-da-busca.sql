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
