use std::fs::{self, File, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

use crate::Error;
use crate::backup::{backups_folder, set_damaged_aside};
use crate::connection::{database_path, index_path, journal_path, now};
use crate::journal::{JournalIdentity, Note, has_same_content, index_on_disk};
use crate::journal_pages::{are_all_in_the_database, has_changes, is_described_by};
use crate::session::leave_the_journal_alone;

fn kept_path(folder: &Path) -> PathBuf {
    folder.join("kept.journal")
}

pub(crate) struct Presence {
    lock: Option<File>,
    folder: PathBuf,
    leaves_in_order: bool,
}

impl Presence {
    pub(crate) const fn new(lock: Option<File>, folder: PathBuf) -> Self {
        Self {
            lock,
            folder,
            leaves_in_order: false,
        }
    }

    pub(crate) fn keep(&self, journal: Option<JournalIdentity>) {
        if let Some(journal) = journal.filter(|_| self.lock.is_some()) {
            let _some_disks_have_no_second_names = keep(&self.folder, journal);
        }
    }

    pub(crate) const fn leave_in_order(&mut self) {
        self.leaves_in_order = true;
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        let is_the_last = || {
            self.lock
                .as_ref()
                .is_some_and(|lock| lock.try_lock().is_ok())
        };
        if self.leaves_in_order && is_the_last() {
            let _the_next_one_looks_at_it = forget_if_closed(&self.folder);
        }
    }
}

fn keep(folder: &Path, journal: JournalIdentity) -> Result<(), Error> {
    let kept = kept_path(folder);
    if is_the_same_file(&kept, journal) {
        return Ok(());
    }
    match fs::hard_link(journal_path(folder), &kept) {
        Err(cause) if cause.kind() == ErrorKind::AlreadyExists => {
            replace_the_old_name(folder, journal)
        }
        named => named.map_err(Error::file(&kept)),
    }
}

fn replace_the_old_name(folder: &Path, journal: JournalIdentity) -> Result<(), Error> {
    let kept = kept_path(folder);
    let temporary = second_name(folder, &journal_path(folder))?;
    if !is_the_same_file(&temporary, journal) {
        return fs::remove_file(&temporary).map_err(Error::file(&temporary));
    }
    if !are_all_in_the_database(&kept, &database_path(folder)).unwrap_or(false) {
        set_aside(folder)?;
    }
    fs::rename(&temporary, &kept).map_err(Error::file(&kept))?;
    let _it_had_the_right_name_already = fs::remove_file(&temporary);
    Ok(())
}

fn second_name(folder: &Path, file: &Path) -> Result<PathBuf, Error> {
    let name = folder.join("kept.new");
    let _left_by_a_killed_program = fs::remove_file(&name);
    fs::hard_link(file, &name).map_err(Error::file(file))?;
    Ok(name)
}

fn is_the_same_file(place: &Path, journal: JournalIdentity) -> bool {
    fs::metadata(place).is_ok_and(|data| JournalIdentity::of(&data) == journal)
}

fn is_an_old_name(folder: &Path) -> bool {
    let kept = fs::metadata(kept_path(folder)).ok();
    kept.is_some_and(|data| !is_the_same_file(&journal_path(folder), JournalIdentity::of(&data)))
}

pub(crate) fn bring_back(folder: &Path) -> Result<(), Error> {
    if !is_an_old_name(folder) {
        return Ok(());
    }
    let inside = File::open(folder).map_err(Error::file(folder))?;
    match inside.try_lock() {
        Ok(()) => bring_back_in_turn(folder),
        Err(_) => Ok(()),
    }
}

pub(crate) fn bring_back_in_turn(folder: &Path) -> Result<(), Error> {
    if !is_an_old_name(folder) {
        return Ok(());
    }
    let (path, kept) = (journal_path(folder), kept_path(folder));
    let data = fs::metadata(&kept).map_err(Error::file(&kept))?;
    let is_saved = are_all_in_the_database(&kept, &database_path(folder)).unwrap_or(false);
    let is_already_there = || has_same_content(&kept, &path).unwrap_or(false);
    if is_saved || is_already_there() {
        return forget(folder);
    }
    let belongs = belongs_to_the_database(folder, &data);
    let is_empty = path.exists() && !has_changes(&path).unwrap_or(true);
    if belongs && is_empty && is_described_by(&kept, &index_path(folder)).unwrap_or(false) {
        set_damaged_aside(folder)?;
        return name_over(folder);
    }
    if is_empty {
        delete_an_unused_journal(folder)?;
    }
    if path.exists() || !belongs {
        return set_aside(folder);
    }
    set_damaged_aside(folder)?;
    match fs::hard_link(&kept, &path) {
        Err(cause) if cause.kind() == ErrorKind::AlreadyExists => set_aside(folder),
        named => named.map_err(Error::file(&path)),
    }
}

fn name_over(folder: &Path) -> Result<(), Error> {
    let path = journal_path(folder);
    let temporary = second_name(folder, &kept_path(folder))?;
    fs::rename(&temporary, &path).map_err(Error::file(&path))
}

fn belongs_to_the_database(folder: &Path, kept: &Metadata) -> bool {
    let Some((database, files)) =
        Note::remembered(folder).and_then(|note| Some((note.database, note.files?)))
    else {
        return false;
    };
    let is_the_noted = |present: &Metadata| {
        present.ino() == database && files.journal == JournalIdentity::of(kept)
    };
    let nobody_closed_it_later = files.index.is_some() && files.index == index_on_disk(folder);
    fs::metadata(database_path(folder)).is_ok_and(|present| {
        let database_changed = (present.mtime(), present.mtime_nsec());
        let name_was_deleted = (kept.ctime(), kept.ctime_nsec());
        is_the_noted(&present) && (nobody_closed_it_later || database_changed <= name_was_deleted)
    })
}

fn delete_an_unused_journal(folder: &Path) -> Result<(), Error> {
    let path = journal_path(folder);
    let alone = Connection::open(database_path(folder))?;
    alone.busy_timeout(Duration::ZERO)?;
    let answer = alone.execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE; ROLLBACK;");
    if answer.is_ok() {
        fs::remove_file(&path).map_err(Error::file(path))?;
    }
    leave_the_journal_alone(&alone);
    Ok(())
}

fn set_aside(folder: &Path) -> Result<(), Error> {
    let kept = kept_path(folder);
    if fs::metadata(&kept).is_ok_and(|data| data.nlink() > 1) {
        return fs::remove_file(&kept).map_err(Error::file(&kept));
    }
    let aside = backups_folder(folder)?.join(format!("replaced-{}.db-wal", now()));
    fs::rename(&kept, aside).map_err(Error::file(&kept))
}

pub(crate) fn forget_if_closed(folder: &Path) -> Result<(), Error> {
    let is_closed = !journal_path(folder).exists() && !index_path(folder).exists();
    match is_closed {
        true => forget(folder),
        false => Ok(()),
    }
}

pub(crate) fn forget(folder: &Path) -> Result<(), Error> {
    match fs::remove_file(kept_path(folder)) {
        Err(cause) if cause.kind() != ErrorKind::NotFound => {
            Err(Error::file(kept_path(folder))(cause))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Author, CheckDepth, Effect, Library, Reader, check, repair, restore};

    fn library(folder: &Path) -> Library {
        Library::open_or_create(folder, Author::screen("test")).expect("it is in place")
    }

    fn folders(folder: &Path) -> usize {
        let folders = Reader::open(folder).and_then(|reader| reader.folders());
        folders.expect("it reads").len()
    }

    fn backups(folder: &Path) -> Vec<String> {
        fs::read_dir(folder.join("backups"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn with_an_old_name_left_behind(folder: &Path) {
        let mut library = library(folder);
        library.create_folder("one", None).expect("it is in place");
        let aside = folder.with_extension("aside");
        fs::hard_link(kept_path(folder), &aside).expect("the disk has second names");
        drop(library);
        fs::rename(&aside, kept_path(folder)).expect("both are in the temporary folder");
    }

    #[test]
    fn the_journal_has_a_second_name_only_while_the_library_is_open() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        let number = |place: PathBuf| fs::metadata(place).expect("it is there").ino();
        let mut first = library(folder);
        first.create_folder("one", None).expect("it is in place");
        let second = Reader::open(folder).expect("it is in place");
        assert_eq!(number(kept_path(folder)), number(journal_path(folder)));
        drop(first);
        assert_eq!(number(kept_path(folder)), number(journal_path(folder)));
        drop(second);
        assert!(!kept_path(folder).exists());
        assert_eq!(backups(folder), Vec::<String>::new());
    }

    #[test]
    fn checking_repairing_and_restoring_leave_nothing_behind() {
        let (inside, outside) = (tempfile::tempdir(), tempfile::tempdir());
        let inside = inside.expect("the temporary folder accepts writes");
        let outside = outside.expect("the temporary folder accepts writes");
        let (folder, copy) = (inside.path(), outside.path().join("copy"));
        let library = library(folder);
        let copied = library.back_up_to(&copy, &|_, _| {});
        copied.expect("there is space");
        drop(library);
        let author = Author::screen("test");
        check(folder, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert!(!kept_path(folder).exists());
        repair(folder, author, Effect::Apply, &|_, _| {}).expect("it is healthy");
        assert!(!kept_path(folder).exists());
        restore(folder, &copy, Effect::Apply, &|_, _| {}).expect("the backup is whole");
        assert!(!kept_path(folder).exists());
        assert_eq!(folders(folder), 0);
    }

    #[test]
    fn an_old_name_left_by_a_program_that_ended_while_closing_changes_nothing() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        with_an_old_name_left_behind(folder);
        assert_eq!(folders(folder), 1);
        assert!(!kept_path(folder).exists());
        assert_eq!(backups(folder), Vec::<String>::new());
    }

    #[test]
    fn a_name_left_from_an_earlier_journal_gives_way_to_the_present_one() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        drop(library(folder));
        fs::write(kept_path(folder), "").expect("the folder accepts writes");
        let earlier = JournalIdentity::of(&fs::metadata(kept_path(folder)).expect("it is there"));
        let other = Connection::open(database_path(folder)).expect("it is in place");
        other
            .query_row("SELECT count(*) FROM folder", [], |_| Ok(()))
            .expect("it reads");
        let present = fs::metadata(journal_path(folder)).expect("it is in use");
        keep(folder, earlier).expect("the disk has second names");
        assert!(is_the_same_file(&kept_path(folder), earlier));
        keep(folder, JournalIdentity::of(&present)).expect("the disk has second names");
        assert!(!is_an_old_name(folder));
        assert_eq!(backups(folder), Vec::<String>::new());
        assert!(!folder.join("kept.new").exists());
    }

    #[test]
    fn whoever_repairs_does_not_wait_for_whoever_waits_to_open() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        with_an_old_name_left_behind(folder);
        let _opening = crate::connection::lock_opening(folder).expect("nobody else opens it");
        bring_back(folder).expect("it does not wait");
        assert!(!is_an_old_name(folder));
    }

    #[test]
    fn an_empty_journal_that_nobody_uses_does_not_hide_the_changes() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        for is_in_use in [false, true] {
            drop(library(folder));
            let other = Connection::open(database_path(folder)).expect("it is in place");
            leave_the_journal_alone(&other);
            other
                .execute("INSERT INTO app_data VALUES ('other', 'key', x'00')", [])
                .expect("nobody else is in the library");
            fs::rename(journal_path(folder), kept_path(folder)).expect("it was just written");
            drop(other);
            fs::write(journal_path(folder), "").expect("the folder accepts writes");
            let user = Connection::open(database_path(folder)).expect("it is in place");
            if is_in_use {
                let count = "SELECT count(*) FROM folder";
                user.query_row(count, [], |_| Ok(())).expect("it reads");
            }
            delete_an_unused_journal(folder).expect("the folder accepts writes");
            assert_eq!(journal_path(folder).exists(), is_in_use);
            drop(user);
            forget(folder).expect("the folder accepts writes");
        }
    }

    #[test]
    fn an_old_name_never_goes_over_what_was_written_later() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        with_an_old_name_left_behind(folder);
        let other = rusqlite::Connection::open(database_path(folder)).expect("it is in place");
        other
            .execute("UPDATE folder SET name = 'two'", [])
            .expect("nobody else is in the library");
        drop(other);
        let kept = Reader::open(folder).expect("it is in place");
        assert_eq!(kept.folders().expect("it reads")[0].name, "two");
        assert!(backups(folder)[0].starts_with("replaced-"));
        drop(kept);
        assert!(!kept_path(folder).exists());
    }
}
