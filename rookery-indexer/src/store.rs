use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::protocol::Part;
use crate::{Failure, ItemKey, Vector};

const RECIPE: u32 = 3;
const SCHEMA_VERSION: u32 = 2;
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) type Fingerprint = [u8; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Slot {
    pub item: ItemKey,
    pub part: Part,
}

pub(crate) trait VectorStore: Send {
    fn read_all(&self, receive: &mut dyn FnMut(Slot, Vector)) -> Result<(), Failure>;
    fn read(&self, slot: Slot) -> Result<Option<Vector>, Failure>;
    fn fingerprint(&self, slot: Slot) -> Result<Option<Fingerprint>, Failure>;
    fn write(
        &mut self,
        slot: Slot,
        fingerprint: Fingerprint,
        vector: &Vector,
    ) -> Result<(), Failure>;
    fn delete(&mut self, slots: &[Slot]) -> Result<(), Failure>;
}

pub(crate) struct SqliteVectors {
    connection: Connection,
}

impl SqliteVectors {
    pub fn open(library: &Path) -> Result<Self, Failure> {
        Ok(Self {
            connection: connect(library)?,
        })
    }
}

impl VectorStore for SqliteVectors {
    fn read_all(&self, receive: &mut dyn FnMut(Slot, Vector)) -> Result<(), Failure> {
        let mut statement = self
            .connection
            .prepare("SELECT item, parte, numeros FROM vetor WHERE receita = ?1")?;
        let mut rows = statement.query([RECIPE])?;
        while let Some(row) = rows.next()? {
            let slot = Slot {
                item: ItemKey::from(row.get::<_, [u8; 16]>(0)?),
                part: Part::from_code(row.get(1)?),
            };
            receive(slot, Vector::from_bytes(row.get(2)?));
        }
        Ok(())
    }

    fn read(&self, slot: Slot) -> Result<Option<Vector>, Failure> {
        let bytes = self
            .connection
            .prepare_cached(
                "SELECT numeros FROM vetor WHERE item = ?1 AND parte = ?2 AND receita = ?3",
            )?
            .query_row(
                params![slot.item.bytes(), slot.part.code(), RECIPE],
                |row| row.get(0),
            )
            .optional()?;
        Ok(bytes.map(Vector::from_bytes))
    }

    fn fingerprint(&self, slot: Slot) -> Result<Option<Fingerprint>, Failure> {
        Ok(self
            .connection
            .prepare_cached(
                "SELECT resumo FROM vetor WHERE item = ?1 AND parte = ?2 AND receita = ?3",
            )?
            .query_row(
                params![slot.item.bytes(), slot.part.code(), RECIPE],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn write(
        &mut self,
        slot: Slot,
        fingerprint: Fingerprint,
        vector: &Vector,
    ) -> Result<(), Failure> {
        self.connection
            .prepare_cached(
                "INSERT OR REPLACE INTO vetor (item, parte, receita, resumo, numeros)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![
                slot.item.bytes(),
                slot.part.code(),
                RECIPE,
                fingerprint,
                vector.to_bytes()
            ])?;
        Ok(())
    }

    fn delete(&mut self, slots: &[Slot]) -> Result<(), Failure> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for slot in slots {
            transaction
                .prepare_cached("DELETE FROM vetor WHERE item = ?1 AND parte = ?2")?
                .execute(params![slot.item.bytes(), slot.part.code()])?;
        }
        transaction.commit()?;
        Ok(())
    }
}

pub(crate) fn connect(library: &Path) -> Result<Connection, Failure> {
    let mut connection = Connection::open(library.join("vetores.db"))?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA cache_size = -2048;
         PRAGMA mmap_size = 0;",
    )?;
    prepare_tables(&mut connection)?;
    Ok(connection)
}

fn prepare_tables(connection: &mut Connection) -> Result<(), Failure> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: u32 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        transaction.execute_batch(&format!(
            "DROP TABLE IF EXISTS vetor;
             DROP TABLE IF EXISTS pendente;
             DROP TABLE IF EXISTS danificado;
             CREATE TABLE vetor (
                 item BLOB NOT NULL,
                 parte INTEGER NOT NULL,
                 receita INTEGER NOT NULL,
                 resumo BLOB NOT NULL,
                 numeros BLOB NOT NULL,
                 PRIMARY KEY (item, parte)
             ) STRICT;
             CREATE TABLE pendente (
                 numero INTEGER PRIMARY KEY AUTOINCREMENT,
                 item BLOB NOT NULL,
                 parte INTEGER NOT NULL,
                 conteudo TEXT NOT NULL,
                 tentativas INTEGER NOT NULL DEFAULT 0,
                 UNIQUE (item, parte)
             ) STRICT;
             CREATE TABLE danificado (
                 item BLOB NOT NULL,
                 parte INTEGER NOT NULL,
                 motivo TEXT NOT NULL,
                 PRIMARY KEY (item, parte)
             ) STRICT;
             PRAGMA user_version = {SCHEMA_VERSION};"
        ))?;
    }
    transaction.commit()?;
    Ok(())
}

impl From<rusqlite::Error> for Failure {
    fn from(cause: rusqlite::Error) -> Self {
        Self::Database(cause.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::DIMENSIONS;

    fn vector(seed: f32) -> Vector {
        let numbers: Vec<f32> = (0..DIMENSIONS).map(|i| (i as f32 * seed).sin()).collect();
        Vector::new(&numbers).expect("the wave is a valid vector")
    }

    fn slots(vectors: &SqliteVectors) -> Vec<Slot> {
        let mut slots = Vec::new();
        vectors
            .read_all(&mut |slot, _| slots.push(slot))
            .expect("the test database can be read");
        slots
    }

    fn appearance(number: u8) -> Slot {
        Slot {
            item: ItemKey::from([number; 16]),
            part: Part::Appearance,
        }
    }

    #[test]
    fn what_was_written_comes_back_the_same_after_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let slot = appearance(7);
        let mut vectors = SqliteVectors::open(folder.path()).unwrap();
        vectors.write(slot, [1; 32], &vector(0.1)).unwrap();
        vectors.write(slot, [2; 32], &vector(0.2)).unwrap();
        drop(vectors);
        let vectors = SqliteVectors::open(folder.path()).unwrap();
        assert_eq!(vectors.read(slot).unwrap(), Some(vector(0.2)));
        assert_eq!(vectors.fingerprint(slot).unwrap(), Some([2; 32]));
        assert_eq!(slots(&vectors), [slot]);
    }

    #[test]
    fn appearance_and_description_of_the_same_item_coexist() {
        let folder = tempfile::tempdir().unwrap();
        let mut vectors = SqliteVectors::open(folder.path()).unwrap();
        let photo = appearance(1);
        let score = Slot {
            part: Part::Description,
            ..photo
        };
        vectors.write(photo, [0; 32], &vector(0.1)).unwrap();
        vectors.write(score, [0; 32], &vector(0.2)).unwrap();
        vectors.delete(&[score, appearance(9)]).unwrap();
        assert_eq!(slots(&vectors), [photo]);
    }

    #[test]
    fn a_vector_made_by_another_model_is_left_out_of_the_comparison() {
        let folder = tempfile::tempdir().unwrap();
        let slot = appearance(7);
        let mut vectors = SqliteVectors::open(folder.path()).unwrap();
        vectors.write(slot, [0; 32], &vector(0.1)).unwrap();
        vectors
            .connection
            .execute("UPDATE vetor SET receita = 0", [])
            .unwrap();
        assert!(slots(&vectors).is_empty());
        assert_eq!(vectors.read(slot).unwrap(), None);
    }

    #[test]
    fn a_database_in_an_old_format_is_rebuilt() {
        let folder = tempfile::tempdir().unwrap();
        Connection::open(folder.path().join("vetores.db"))
            .unwrap()
            .execute_batch("CREATE TABLE vetor (item BLOB PRIMARY KEY, receita, numeros)")
            .unwrap();
        let mut vectors = SqliteVectors::open(folder.path()).unwrap();
        vectors.write(appearance(1), [0; 32], &vector(0.1)).unwrap();
        assert_eq!(slots(&vectors), [appearance(1)]);
    }
}
