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
