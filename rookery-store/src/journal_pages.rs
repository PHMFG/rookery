use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, ErrorKind, Read};
use std::os::unix::fs::FileExt;
use std::path::Path;

const HEADER: usize = 32;
const FRAME_HEADER: usize = 24;
const SESSION: usize = 8;
const SESSION_IN_THE_JOURNAL: u64 = 16;
const SESSION_IN_THE_INDEX: u64 = 32;

struct Pages {
    size: usize,
    count: u32,
    places: BTreeMap<u32, u64>,
}

pub(crate) fn are_all_in_the_database(journal: &Path, database: &Path) -> io::Result<bool> {
    let (journal, database) = (File::open(journal)?, File::open(database)?);
    let Some(pages) = saved_pages(&journal)? else {
        return Ok(true);
    };
    let (mut ours, mut theirs) = (vec![0; pages.size], vec![0; pages.size]);
    for (number, place) in &pages.places {
        if *number > pages.count {
            continue;
        }
        journal.read_exact_at(&mut ours, *place)?;
        let start = u64::from(number.saturating_sub(1)) * pages.size as u64;
        match database.read_exact_at(&mut theirs, start) {
            Err(cause) if cause.kind() == ErrorKind::UnexpectedEof => return Ok(false),
            read => read?,
        }
        if ours != theirs {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn has_changes(journal: &Path) -> io::Result<bool> {
    saved_pages(&File::open(journal)?).map(|pages| pages.is_some())
}

pub(crate) fn is_described_by(journal: &Path, index: &Path) -> io::Result<bool> {
    let (mut ours, mut described) = ([0; SESSION], [0; SESSION]);
    File::open(journal)?.read_exact_at(&mut ours, SESSION_IN_THE_JOURNAL)?;
    File::open(index)?.read_exact_at(&mut described, SESSION_IN_THE_INDEX)?;
    Ok(ours == described)
}

fn saved_pages(journal: &File) -> io::Result<Option<Pages>> {
    let mut content = BufReader::new(journal);
    let mut header = [0; HEADER];
    if !fills(&mut content, &mut header)? {
        return Ok(None);
    }
    let size = number_at(&header, 8) as usize;
    let (mut saved, mut waiting) = (None, BTreeMap::new());
    let mut places = BTreeMap::new();
    let mut place = HEADER as u64;
    let mut frame = vec![0; FRAME_HEADER + size];
    while size > 0 && fills(&mut content, &mut frame)? && frame[8..16] == header[16..24] {
        waiting.insert(number_at(&frame, 0), place + FRAME_HEADER as u64);
        place += frame.len() as u64;
        let count_after_saving = number_at(&frame, 4);
        if count_after_saving > 0 {
            places.append(&mut waiting);
            saved = Some(count_after_saving);
        }
    }
    Ok(saved.map(|count| Pages {
        size,
        count,
        places,
    }))
}

fn fills(content: &mut impl Read, buffer: &mut [u8]) -> io::Result<bool> {
    match content.read_exact(buffer) {
        Err(cause) if cause.kind() == ErrorKind::UnexpectedEof => Ok(false),
        read => read.map(|()| true),
    }
}

fn number_at(bytes: &[u8], place: usize) -> u32 {
    bytes[place..place + 4]
        .iter()
        .fold(0, |number, byte| number << 8 | u32::from(*byte))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rusqlite::Connection;
    use rusqlite::config::DbConfig;

    use super::{are_all_in_the_database, is_described_by};

    #[test]
    fn a_journal_is_only_saved_when_each_page_is_the_same_in_the_database() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        let (path, journal) = (folder.path().join("a.db"), folder.path().join("a.db-wal"));
        let database = Connection::open(&path).expect("the folder is new");
        database
            .execute_batch(
                "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
                 CREATE TABLE text (content TEXT);",
            )
            .expect("nobody else has it");
        database
            .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
            .expect("nobody else has it");
        let write = |times: usize| {
            for _ in 0..times {
                database
                    .execute("INSERT INTO text VALUES (hex(randomblob(900)))", [])
                    .expect("nobody else has it");
            }
        };
        let is_saved = || are_all_in_the_database(&journal, &path).expect("both are there");
        write(50);
        assert!(!is_saved());
        database
            .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()))
            .expect("nobody else has it");
        assert!(is_saved());
        write(1);
        assert!(!is_saved());
        let index = folder.path().join("a.db-shm");
        assert!(is_described_by(&journal, &index).expect("both are there"));
        assert!(!is_described_by(&journal, &path).expect("both are there"));
        fs::write(&journal, "").expect("the folder accepts writes");
        assert!(is_saved());
    }
}
