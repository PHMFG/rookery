use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use rustix::fs::{CWD, RenameFlags, fsync, renameat_with};
use rustix::io::Errno;

use crate::{Error, Revision, read};

const TIME_TO_FINISH_SAVING: Duration = Duration::from_millis(5);

pub(crate) struct Draft<'a> {
    draft: PathBuf,
    path: &'a Path,
    time_to_finish_saving: Duration,
}

impl<'a> Draft<'a> {
    pub(crate) fn beside(folder: &Path, path: &'a Path) -> Self {
        let name = path.file_name().unwrap_or_default();
        let short_name = &blake3::hash(name.as_bytes()).to_hex()[..16];
        Self {
            draft: folder.join(format!(".{short_name}.rookery-draft")),
            path,
            time_to_finish_saving: TIME_TO_FINISH_SAVING,
        }
    }

    pub(crate) fn create(self, bytes: &[u8]) -> Result<(), Error> {
        self.discard()?;
        self.fill(bytes)?;
        let moved = match self.rename(RenameFlags::NOREPLACE) {
            Err(cause) if is_unsupported(cause) => self.create_without_a_swap(),
            moved => moved.map_err(Into::into),
        };
        match moved {
            Err(cause) if cause.kind() == ErrorKind::AlreadyExists => self.give_up(),
            Err(cause) => Err(self.fail(cause)),
            Ok(()) => Ok(()),
        }
    }

    pub(crate) fn replace(self, bytes: &[u8], old: Revision) -> Result<(), Error> {
        self.discard()?;
        fs::copy(self.path, &self.draft).map_err(Error::file(self.path))?;
        self.fill(bytes)?;
        let new = Revision::of(bytes);
        match self.rename(RenameFlags::EXCHANGE) {
            Ok(()) => self.settle(old, new),
            Err(Errno::NOENT) => self.give_up(),
            Err(cause) if is_unsupported(cause) => self.replace_without_a_swap(old),
            Err(cause) => Err(self.fail(cause.into())),
        }
    }

    fn settle(&self, old: Revision, new: Revision) -> Result<(), Error> {
        let mut expected = old;
        let mut in_place = new;
        loop {
            let displaced = self.displaced_revision()?;
            if displaced == expected {
                break;
            }
            match self.rename(RenameFlags::EXCHANGE) {
                Ok(()) => {}
                Err(Errno::NOENT) => return self.bring_back(),
                Err(cause) => return Err(Error::file(&self.draft)(cause)),
            }
            expected = in_place;
            in_place = displaced;
        }
        if in_place == new {
            self.discard()
        } else {
            self.give_up()
        }
    }

    fn displaced_revision(&self) -> Result<Revision, Error> {
        let saved = fs::metadata(&self.draft)
            .and_then(|metadata| metadata.modified())
            .map_err(Error::file(&self.draft))?;
        if saved.elapsed().unwrap_or_default() < self.time_to_finish_saving {
            sleep(self.time_to_finish_saving);
        }
        Ok(read(&self.draft)?.revision)
    }

    fn bring_back(&self) -> Result<(), Error> {
        match self.rename(RenameFlags::NOREPLACE) {
            Ok(()) => Err(self.changed()),
            Err(Errno::EXIST) => self.give_up(),
            Err(cause) => Err(Error::file(&self.draft)(cause)),
        }
    }

    fn create_without_a_swap(&self) -> std::io::Result<()> {
        File::create_new(self.path)?;
        fs::rename(&self.draft, self.path)
    }

    fn replace_without_a_swap(&self, old: Revision) -> Result<(), Error> {
        if read(self.path)?.revision != old {
            return self.give_up();
        }
        fs::rename(&self.draft, self.path).map_err(|cause| self.fail(cause))
    }

    fn fill(&self, bytes: &[u8]) -> Result<(), Error> {
        File::create(&self.draft)
            .and_then(|mut file| {
                file.write_all(bytes)?;
                Ok(fsync(&file)?)
            })
            .map_err(|cause| self.fail(cause))
    }

    fn rename(&self, how: RenameFlags) -> Result<(), Errno> {
        renameat_with(CWD, &self.draft, CWD, self.path, how)
    }

    fn give_up(&self) -> Result<(), Error> {
        self.discard()?;
        Err(self.changed())
    }

    fn changed(&self) -> Error {
        Error::Changed {
            path: self.path.to_owned(),
        }
    }

    fn fail(&self, cause: std::io::Error) -> Error {
        let _the_next_write_discards_it = self.discard();
        Error::file(self.path)(cause)
    }

    fn discard(&self) -> Result<(), Error> {
        match fs::remove_file(&self.draft) {
            Err(cause) if cause.kind() != ErrorKind::NotFound => {
                Err(Error::file(&self.draft)(cause))
            }
            _ => Ok(()),
        }
    }
}

fn is_unsupported(cause: Errno) -> bool {
    matches!(cause, Errno::NOTSUP | Errno::OPNOTSUPP | Errno::INVAL)
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::Write;
    use std::thread::{sleep, spawn};
    use std::time::Duration;

    use super::Draft;
    use crate::{Error, Revision};

    fn page(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("page.md");
        fs::write(&path, text).unwrap();
        (folder, path)
    }

    #[test]
    fn what_someone_saved_during_the_swap_goes_back_to_its_place() {
        let (folder, path) = page("saved by an editor");
        let draft = Draft::beside(folder.path(), &path);
        let answer = draft.replace(b"ours", Revision::of(b"what we read"));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(fs::read(&path).unwrap(), b"saved by an editor");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn what_someone_saved_over_ours_is_the_one_that_stays() {
        let (folder, path) = page("the editor again");
        let draft = Draft::beside(folder.path(), &path);
        fs::write(&draft.draft, "the editor").unwrap();
        let answer = draft.settle(Revision::of(b"what we read"), Revision::of(b"ours"));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(fs::read(&path).unwrap(), b"the editor again");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn what_someone_saved_comes_back_even_if_the_file_is_gone() {
        let (folder, path) = page("");
        let draft = Draft::beside(folder.path(), &path);
        fs::remove_file(&path).unwrap();
        fs::write(&draft.draft, "the editor").unwrap();
        let answer = draft.settle(Revision::of(b"what we read"), Revision::of(b"ours"));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(fs::read(&path).unwrap(), b"the editor");
    }

    #[test]
    fn an_editor_in_the_middle_of_saving_over_the_file_finishes_in_its_place() {
        let (folder, path) = page("ours");
        let mut draft = Draft::beside(folder.path(), &path);
        draft.time_to_finish_saving = Duration::from_millis(500);
        let mut saving = File::create(&draft.draft).unwrap();
        let editor = spawn(move || {
            sleep(Duration::from_millis(50));
            saving.write_all(b"the editor").unwrap();
        });
        let answer = draft.settle(Revision::of(b""), Revision::of(b"ours"));
        editor.join().unwrap();
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(fs::read(&path).unwrap(), b"the editor");
    }

    #[test]
    fn a_disk_that_cannot_swap_still_refuses_a_file_that_changed() {
        let (folder, path) = page("old");
        let draft = Draft::beside(folder.path(), &path);
        fs::write(&draft.draft, "new").unwrap();
        let answer = draft.replace_without_a_swap(Revision::of(b"what we read"));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        fs::write(&draft.draft, "new").unwrap();
        draft.replace_without_a_swap(Revision::of(b"old")).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        fs::write(&draft.draft, "newer").unwrap();
        assert!(draft.create_without_a_swap().is_err());
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }
}
