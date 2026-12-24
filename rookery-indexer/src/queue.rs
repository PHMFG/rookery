use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::store::{Slot, connect};
use crate::{Content, DamagedItem, Failure, ItemKey, NewItem};

const MAX_ATTEMPTS: u32 = 3;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pending {
    pub number: i64,
    pub item: ItemKey,
    pub content: Content,
}

struct Leased {
    number: i64,
    company: Company,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Company {
    Shared,
    Alone,
}

pub(crate) struct Queue {
    connection: Connection,
    leased: Vec<Leased>,
}

impl Queue {
    pub fn open(library: &Path) -> Result<Self, Failure> {
        Ok(Self {
            connection: connect(library)?,
            leased: Vec::new(),
        })
    }

    pub fn push(&mut self, new_items: &[NewItem]) -> Result<(), Failure> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for NewItem { item, content } in new_items {
            check_path(content)?;
            let part = content.part().code();
            let encoded = serde_json::to_string(content)
                .map_err(|cause| Failure::Request(cause.to_string()))?;
            transaction
                .prepare_cached("DELETE FROM danificado WHERE item = ?1 AND parte = ?2")?
                .execute(params![item.bytes(), part])?;
            transaction
                .prepare_cached(
                    "INSERT OR REPLACE INTO pendente (item, parte, conteudo) VALUES (?1, ?2, ?3)",
                )?
                .execute(params![item.bytes(), part, encoded])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn next(&mut self) -> Result<Option<Pending>, Failure> {
        while let Some((pending, attempts)) = self.first_free()? {
            if attempts >= MAX_ATTEMPTS {
                self.reject(&pending, "a leitura parou no meio várias vezes")?;
                continue;
            }
            let company = if attempts == 0 {
                Company::Shared
            } else {
                Company::Alone
            };
            if !self.fits(company) {
                return Ok(None);
            }
            self.connection
                .prepare_cached(
                    "UPDATE pendente SET tentativas = tentativas + 1 WHERE numero = ?1",
                )?
                .execute([pending.number])?;
            self.leased.push(Leased {
                number: pending.number,
                company,
            });
            return Ok(Some(pending));
        }
        Ok(None)
    }

    fn first_free(&self) -> Result<Option<(Pending, u32)>, Failure> {
        let mut statement = self.connection.prepare_cached(
            "SELECT numero, item, conteudo, tentativas
             FROM pendente ORDER BY numero DESC LIMIT ?1",
        )?;
        for row in statement.query_map([self.leased.len() + 1], read_row)? {
            let (pending, attempts) = row?;
            if !self
                .leased
                .iter()
                .any(|leased| leased.number == pending.number)
            {
                return Ok(Some((pending, attempts)));
            }
        }
        Ok(None)
    }

    fn fits(&self, company: Company) -> bool {
        self.leased.is_empty()
            || company == Company::Shared
                && self
                    .leased
                    .iter()
                    .all(|leased| leased.company == Company::Shared)
    }

    pub fn release(&mut self, pending: &Pending) {
        self.leased.retain(|leased| leased.number != pending.number);
    }

    pub fn put_back(&mut self, pending: &Pending) -> Result<(), Failure> {
        self.release(pending);
        self.connection
            .prepare_cached("UPDATE pendente SET tentativas = tentativas - 1 WHERE numero = ?1")?
            .execute([pending.number])?;
        Ok(())
    }

    pub fn is_still_waiting(&self, pending: &Pending) -> Result<bool, Failure> {
        let found = self
            .connection
            .prepare_cached("SELECT 1 FROM pendente WHERE numero = ?1")?
            .query_row([pending.number], |_| Ok(()))
            .optional()?;
        Ok(found.is_some())
    }

    pub fn complete(&mut self, pending: &Pending) -> Result<(), Failure> {
        self.release(pending);
        self.connection
            .prepare_cached("DELETE FROM pendente WHERE numero = ?1")?
            .execute([pending.number])?;
        Ok(())
    }

    pub fn reject(&mut self, pending: &Pending, reason: &str) -> Result<(), Failure> {
        self.release(pending);
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let removed =
            transaction.execute("DELETE FROM pendente WHERE numero = ?1", [pending.number])?;
        if removed > 0 {
            transaction.execute(
                "INSERT OR REPLACE INTO danificado (item, parte, motivo) VALUES (?1, ?2, ?3)",
                params![pending.item.bytes(), pending.content.part().code(), reason],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn forget(&mut self, slots: &[Slot]) -> Result<(), Failure> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for slot in slots {
            for sql in [
                "DELETE FROM pendente WHERE item = ?1 AND parte = ?2",
                "DELETE FROM danificado WHERE item = ?1 AND parte = ?2",
            ] {
                transaction
                    .prepare_cached(sql)?
                    .execute(params![slot.item.bytes(), slot.part.code()])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn knows(&self, item: ItemKey) -> Result<bool, Failure> {
        let found = self
            .connection
            .prepare_cached(
                "SELECT 1 FROM pendente WHERE item = ?1
                 UNION ALL SELECT 1 FROM danificado WHERE item = ?1",
            )?
            .query_row([item.bytes()], |_| Ok(()))
            .optional()?;
        Ok(found.is_some())
    }

    pub fn size(&self) -> Result<usize, Failure> {
        Ok(self
            .connection
            .query_row("SELECT count(*) FROM pendente", [], |row| row.get(0))?)
    }

    pub fn damaged(&self) -> Result<Vec<DamagedItem>, Failure> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT item, motivo FROM danificado ORDER BY item")?;
        let damaged = statement
            .query_map([], |row| {
                Ok(DamagedItem {
                    item: ItemKey::from(row.get::<_, [u8; 16]>(0)?),
                    reason: row.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(damaged)
    }
}

fn check_path(content: &Content) -> Result<(), Failure> {
    let path = match content {
        Content::Image(path) | Content::Document { file: path, .. } => path,
        Content::Text { .. } => return Ok(()),
    };
    if path.is_absolute() && path.to_str().is_some() {
        Ok(())
    } else {
        Err(Failure::Request(format!(
            "{} não é um caminho completo",
            path.display()
        )))
    }
}

fn read_row(row: &Row<'_>) -> rusqlite::Result<(Pending, u32)> {
    let encoded: String = row.get(2)?;
    let content = serde_json::from_str(&encoded).map_err(|cause| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, cause.into())
    })?;
    let pending = Pending {
        number: row.get(0)?,
        item: ItemKey::from(row.get::<_, [u8; 16]>(1)?),
        content,
    };
    Ok((pending, row.get(3)?))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn new_item(number: u8) -> NewItem {
        NewItem {
            item: ItemKey::from([number; 16]),
            content: Content::Image(PathBuf::from(format!("/{number}.png"))),
        }
    }

    fn queue(folder: &Path, count: u8) -> Queue {
        let mut queue = Queue::open(folder).expect("a fila de teste abre");
        queue
            .push(&(1..=count).map(new_item).collect::<Vec<_>>())
            .expect("a fila de teste recebe itens");
        queue
    }

    fn next(queue: &mut Queue) -> Option<ItemKey> {
        queue
            .next()
            .expect("a fila de teste pode ser lida")
            .map(|pending| pending.item)
    }

    #[test]
    fn the_newest_come_out_first_and_each_comes_out_once() {
        let folder = tempfile::tempdir().unwrap();
        let mut queue = queue(folder.path(), 3);
        assert_eq!(next(&mut queue), Some(new_item(3).item));
        queue.push(&[new_item(4)]).unwrap();
        assert_eq!(next(&mut queue), Some(new_item(4).item));
        assert_eq!(next(&mut queue), Some(new_item(2).item));
        assert_eq!(next(&mut queue), Some(new_item(1).item));
        assert_eq!(next(&mut queue), None);
    }

    #[test]
    fn only_the_item_that_crashes_the_program_is_marked() {
        let folder = tempfile::tempdir().unwrap();
        let mut first = queue(folder.path(), 3);
        assert_eq!(next(&mut first), Some(new_item(3).item));
        assert_eq!(next(&mut first), Some(new_item(2).item));
        drop(first);
        for _ in 1..MAX_ATTEMPTS {
            let mut crashed = Queue::open(folder.path()).unwrap();
            assert_eq!(next(&mut crashed), Some(new_item(3).item));
            assert_eq!(next(&mut crashed), None);
        }
        let mut queue = Queue::open(folder.path()).unwrap();
        let second = queue.next().unwrap().unwrap();
        assert_eq!(second.item, new_item(2).item);
        assert_eq!(next(&mut queue), None);
        queue.complete(&second).unwrap();
        assert_eq!(next(&mut queue), Some(new_item(1).item));
        let damaged = queue.damaged().unwrap();
        assert_eq!(damaged.len(), 1);
        assert_eq!(damaged[0].item, new_item(3).item);
    }

    #[test]
    fn putting_back_does_not_count_as_an_attempt() {
        let folder = tempfile::tempdir().unwrap();
        let mut queue = queue(folder.path(), 1);
        for _ in 0..=MAX_ATTEMPTS {
            let pending = queue.next().unwrap().unwrap();
            queue.put_back(&pending).unwrap();
        }
        assert!(queue.damaged().unwrap().is_empty());
    }

    #[test]
    fn sending_again_clears_the_mark_and_the_new_content_counts() {
        let folder = tempfile::tempdir().unwrap();
        let mut queue = queue(folder.path(), 1);
        let old = queue.next().unwrap().unwrap();
        queue.reject(&old, "danificado").unwrap();
        queue.push(&[new_item(1)]).unwrap();
        let recent = queue.next().unwrap().unwrap();
        assert!(queue.damaged().unwrap().is_empty());
        assert!(!queue.is_still_waiting(&old).unwrap());
        assert!(queue.is_still_waiting(&recent).unwrap());
    }

    #[test]
    fn an_incomplete_path_is_rejected_on_entry() {
        let folder = tempfile::tempdir().unwrap();
        let mut queue = queue(folder.path(), 0);
        let relative = NewItem {
            content: Content::Image("gato.png".into()),
            ..new_item(1)
        };
        assert!(matches!(queue.push(&[relative]), Err(Failure::Request(_))));
    }
}
