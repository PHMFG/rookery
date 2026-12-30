use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::sleep;
use std::time::Duration;

use rustix::fs::{CWD, RenameFlags, fsync, renameat_with};
use rustix::io::Errno;

use crate::move_file::{is_unsupported, move_without_replacing};
use crate::{Error, Revision, read};

pub(crate) const DRAFT_EXTENSION: &str = "rookery-draft";
const UNFINISHED: &str = "draft";
const TIME_TO_FINISH_SAVING: Duration = Duration::from_millis(5);
static DRAFTS: AtomicU64 = AtomicU64::new(0);

pub(crate) struct Draft<'a> {
    folder: PathBuf,
    path: &'a Path,
    time_to_finish_saving: Duration,
}

impl<'a> Draft<'a> {
    pub(crate) fn beside(folder: &Path, path: &'a Path) -> Self {
        let name = path.file_name().unwrap_or_default();
        let short_name = &blake3::hash(name.as_bytes()).to_hex()[..16];
        Self {
            folder: folder.join(format!(".{short_name}.{DRAFT_EXTENSION}")),
            path,
            time_to_finish_saving: TIME_TO_FINISH_SAVING,
        }
    }

    pub(crate) fn finish_what_was_left(&self) -> Result<(), Error> {
        let left = match fs::read_dir(&self.folder) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(()),
            left => left.map_err(Error::file(&self.folder))?,
        };
        for left in left {
            let left = left.map_err(Error::file(&self.folder))?.path();
            match Swap::from_name(&left) {
                Some(swap) => self.finish(&swap)?,
                None if left.extension() == Some(OsStr::new(UNFINISHED)) => discard(&left)?,
                None => {}
            }
        }
        self.close();
        Ok(())
    }

    fn finish(&self, swap: &Swap) -> Result<(), Error> {
        let left = self.displaced_revision(swap)?;
        if left == swap.old || left == swap.new {
            return discard(&swap.place);
        }
        match read(self.path) {
            Ok(contents) if contents.revision == swap.new => {
                match rename(&swap.place, self.path, RenameFlags::EXCHANGE) {
                    Ok(()) => self.settle(swap, swap.new, left).map(|_in_place| ()),
                    Err(_) => self.leave_in_sight(swap),
                }
            }
            _ => self.leave_in_sight(swap),
        }
    }

    pub(crate) fn create(self, bytes: &[u8]) -> Result<(), Error> {
        let draft = self.open()?;
        let created = self.fill(&draft, bytes).and_then(|()| {
            match rename(&draft, self.path, RenameFlags::NOREPLACE) {
                Err(cause) if is_unsupported(cause) => self.create_without_a_swap(&draft),
                moved => moved.map_err(|cause| self.refusal(cause.into())),
            }
        });
        discard(&draft)?;
        self.close();
        created
    }

    pub(crate) fn replace(self, bytes: &[u8], old: Revision) -> Result<(), Error> {
        let draft = self.open()?;
        let swap = Swap::new(&self.folder, old, Revision::of(bytes));
        let ready = fs::copy(self.path, &draft)
            .map_err(|cause| self.refusal(cause))
            .and_then(|_copied| self.fill(&draft, bytes))
            .and_then(|()| fs::rename(&draft, &swap.place).map_err(Error::file(&draft)));
        let replaced = match ready {
            Ok(()) => self.swap(&swap),
            Err(cause) => discard(&draft).and(Err(cause)),
        };
        self.close();
        replaced
    }

    fn swap(&self, swap: &Swap) -> Result<(), Error> {
        let in_place = match rename(&swap.place, self.path, RenameFlags::EXCHANGE) {
            Ok(()) => self.settle(swap, swap.old, swap.new)?,
            Err(cause) if is_unsupported(cause) => return self.replace_without_a_swap(swap),
            Err(cause) => {
                discard(&swap.place)?;
                return Err(self.refusal(cause.into()));
            }
        };
        match in_place == swap.new {
            true => Ok(()),
            false => Err(self.changed()),
        }
    }

    fn settle(
        &self,
        swap: &Swap,
        mut expected: Revision,
        mut in_place: Revision,
    ) -> Result<Revision, Error> {
        loop {
            let displaced = self.displaced_revision(swap)?;
            if displaced == expected {
                discard(&swap.place)?;
                return Ok(in_place);
            }
            self.exchange(swap)?;
            expected = in_place;
            in_place = displaced;
        }
    }

    fn exchange(&self, swap: &Swap) -> Result<(), Error> {
        match rename(&swap.place, self.path, RenameFlags::EXCHANGE) {
            Err(Errno::NOENT) => self.bring_back(swap),
            swapped => swapped.map_err(Error::file(&swap.place)),
        }
    }

    fn bring_back(&self, swap: &Swap) -> Result<(), Error> {
        match move_without_replacing(&swap.place, self.path) {
            Err(cause) if cause.kind() == ErrorKind::AlreadyExists => discard(&swap.place)?,
            moved => moved.map_err(Error::file(&swap.place))?,
        }
        Err(self.changed())
    }

    fn displaced_revision(&self, swap: &Swap) -> Result<Revision, Error> {
        let saved = fs::metadata(&swap.place)
            .and_then(|metadata| metadata.modified())
            .map_err(Error::file(&swap.place))?;
        if saved.elapsed().unwrap_or_default() < self.time_to_finish_saving {
            sleep(self.time_to_finish_saving);
        }
        Ok(read(&swap.place)?.revision)
    }

    fn leave_in_sight(&self, swap: &Swap) -> Result<(), Error> {
        let mut place = self.path.to_owned();
        let mut attempt = 0;
        loop {
            match move_without_replacing(&swap.place, &place) {
                Err(cause) if cause.kind() == ErrorKind::AlreadyExists => {
                    attempt += 1;
                    place = recovered_name(self.path, attempt);
                }
                moved => return moved.map_err(Error::file(&swap.place)),
            }
        }
    }

    fn create_without_a_swap(&self, draft: &Path) -> Result<(), Error> {
        File::create_new(self.path)
            .and_then(|_claimed| fs::rename(draft, self.path))
            .map_err(|cause| self.refusal(cause))
    }

    fn replace_without_a_swap(&self, swap: &Swap) -> Result<(), Error> {
        let replaced = match read(self.path) {
            Ok(contents) if contents.revision == swap.old => {
                fs::rename(&swap.place, self.path).map_err(Error::file(self.path))
            }
            _ => Err(self.changed()),
        };
        discard(&swap.place)?;
        replaced
    }

    fn open(&self) -> Result<PathBuf, Error> {
        fs::create_dir_all(&self.folder).map_err(Error::file(&self.folder))?;
        let number = DRAFTS.fetch_add(1, Ordering::Relaxed);
        Ok(self
            .folder
            .join(format!("{}-{number}.{UNFINISHED}", process::id())))
    }

    fn close(&self) {
        let _something_was_left_inside = fs::remove_dir(&self.folder);
    }

    fn fill(&self, draft: &Path, bytes: &[u8]) -> Result<(), Error> {
        File::create(draft)
            .and_then(|mut file| {
                file.write_all(bytes)?;
                Ok(fsync(&file)?)
            })
            .map_err(Error::file(self.path))
    }

    fn refusal(&self, cause: std::io::Error) -> Error {
        match cause.kind() {
            ErrorKind::NotFound | ErrorKind::AlreadyExists => self.changed(),
            _ => Error::file(self.path)(cause),
        }
    }

    fn changed(&self) -> Error {
        Error::Changed {
            path: self.path.to_owned(),
        }
    }
}

struct Swap {
    place: PathBuf,
    old: Revision,
    new: Revision,
}

impl Swap {
    fn new(folder: &Path, old: Revision, new: Revision) -> Self {
        Self {
            place: folder.join(format!("{old}-{new}")),
            old,
            new,
        }
    }

    fn from_name(place: &Path) -> Option<Self> {
        let (old, new) = place.file_name()?.to_str()?.split_once('-')?;
        Some(Self {
            place: place.to_owned(),
            old: old.to_owned().try_into().ok()?,
            new: new.to_owned().try_into().ok()?,
        })
    }
}

fn recovered_name(path: &Path, attempt: u32) -> PathBuf {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    path.with_file_name(format!("{name} (recovered {attempt}){extension}"))
}

fn rename(from: &Path, to: &Path, how: RenameFlags) -> Result<(), Errno> {
    renameat_with(CWD, from, CWD, to, how)
}

fn discard(draft: &Path) -> Result<(), Error> {
    match fs::remove_file(draft) {
        Err(cause) if cause.kind() != ErrorKind::NotFound => Err(Error::file(draft)(cause)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::thread::{sleep, spawn};
    use std::time::Duration;

    use tempfile::TempDir;

    use super::{Draft, Swap};
    use crate::{Error, Expected, Revision, read, write};

    const OLD: &[u8] = b"what we read";
    const OURS: &[u8] = b"ours";
    const THEIRS: &str = "the editor";

    fn page(text: &str) -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().expect("the test folder answers");
        let path = folder.path().join("page.md");
        fs::write(&path, text).expect("the test folder answers");
        (folder, path)
    }

    fn left_in_the_swap(folder: &TempDir, path: &Path, text: &str) -> Swap {
        let draft = Draft::beside(folder.path(), path);
        let swap = Swap::new(&draft.folder, Revision::of(OLD), Revision::of(OURS));
        fs::create_dir(&draft.folder).expect("the test folder answers");
        fs::write(&swap.place, text).expect("the test folder answers");
        swap
    }

    #[test]
    fn what_a_newer_program_left_beside_the_drafts_is_not_deleted() {
        let (folder, path) = page("what we read");
        let place = Draft::beside(folder.path(), &path).folder;
        fs::create_dir(&place).expect("the test folder answers");
        fs::create_dir(place.join("a folder")).expect("the test folder answers");
        fs::write(place.join("a new name"), THEIRS).expect("the test folder answers");
        fs::write(place.join("1-1.draft"), OURS).expect("the test folder answers");
        write(&path, OURS, Expected::Revision(Revision::of(OLD))).expect("nobody else saved it");
        let theirs = fs::read(place.join("a new name")).expect("it is still there");
        assert_eq!(theirs, THEIRS.as_bytes());
        assert!(!place.join("1-1.draft").exists());
    }

    fn files(folder: &TempDir) -> Vec<(String, String)> {
        let mut files: Vec<_> = fs::read_dir(folder.path())
            .expect("the test folder answers")
            .map(|entry| {
                let entry = entry.expect("the test folder answers");
                let name = entry.file_name().to_string_lossy().into_owned();
                (name, fs::read_to_string(entry.path()).unwrap_or_default())
            })
            .collect();
        files.sort();
        files
    }

    fn only(text: &str) -> Vec<(String, String)> {
        vec![("page.md".to_owned(), text.to_owned())]
    }

    #[test]
    fn what_someone_saved_during_the_swap_goes_back_to_its_place() {
        let (folder, path) = page(THEIRS);
        let answer = Draft::beside(folder.path(), &path).replace(OURS, Revision::of(OLD));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(files(&folder), only(THEIRS));
    }

    #[test]
    fn what_someone_saved_over_ours_is_the_one_that_stays() {
        let (folder, path) = page("the editor again");
        let swap = left_in_the_swap(&folder, &path, THEIRS);
        let draft = Draft::beside(folder.path(), &path);
        let in_place = draft.settle(&swap, swap.old, swap.new).unwrap();
        assert_eq!(in_place, Revision::of(b"the editor again"));
        assert_eq!(fs::read(&path).unwrap(), b"the editor again");
        assert!(!swap.place.exists());
    }

    #[test]
    fn what_someone_saved_comes_back_even_if_the_file_is_gone() {
        let (folder, path) = page("");
        let swap = left_in_the_swap(&folder, &path, THEIRS);
        fs::remove_file(&path).unwrap();
        let answer = Draft::beside(folder.path(), &path).settle(&swap, swap.old, swap.new);
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(fs::read_to_string(&path).unwrap(), THEIRS);
    }

    #[test]
    fn an_editor_in_the_middle_of_saving_over_the_file_finishes_in_its_place() {
        let (folder, path) = page("ours");
        let swap = left_in_the_swap(&folder, &path, "");
        let mut draft = Draft::beside(folder.path(), &path);
        draft.time_to_finish_saving = Duration::from_millis(500);
        let mut saving = File::create(&swap.place).unwrap();
        let editor = spawn(move || {
            sleep(Duration::from_millis(50));
            saving.write_all(THEIRS.as_bytes()).unwrap();
        });
        draft.settle(&swap, Revision::of(b""), swap.new).unwrap();
        editor.join().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), THEIRS);
    }

    #[test]
    fn a_swap_that_nobody_finished_is_finished_by_the_next_write() {
        let (folder, path) = page("ours");
        left_in_the_swap(&folder, &path, THEIRS);
        let answer = write(&path, b"next", Expected::Revision(Revision::of(OURS)));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert_eq!(files(&folder), only(THEIRS));
    }

    #[test]
    fn what_cannot_go_back_to_its_place_stays_in_sight() {
        let (folder, path) = page("written after");
        fs::write(folder.path().join("page (recovered 1).md"), "older").unwrap();
        left_in_the_swap(&folder, &path, THEIRS);
        let current = read(&path).unwrap().revision;
        write(&path, b"next", Expected::Revision(current)).unwrap();
        let expected = [
            ("page (recovered 1).md", "older"),
            ("page (recovered 2).md", THEIRS),
            ("page.md", "next"),
        ];
        assert_eq!(files(&folder), expected.map(|(a, b)| (a.into(), b.into())));
    }

    #[test]
    fn what_a_program_left_and_is_known_goes_away() {
        for known in [OLD, OURS] {
            let (folder, path) = page("written after");
            left_in_the_swap(&folder, &path, std::str::from_utf8(known).unwrap());
            let unfinished = Draft::beside(folder.path(), &path).open().unwrap();
            fs::write(unfinished, "ou").unwrap();
            let current = read(&path).unwrap().revision;
            write(&path, b"next", Expected::Revision(current)).unwrap();
            assert_eq!(files(&folder), only("next"));
        }
    }

    #[test]
    fn a_file_that_disappears_before_it_is_copied_has_changed() {
        let (folder, path) = page("");
        fs::remove_file(&path).unwrap();
        let answer = Draft::beside(folder.path(), &path).replace(OURS, Revision::of(OLD));
        assert!(matches!(answer, Err(Error::Changed { .. })));
        assert!(files(&folder).is_empty());
    }

    #[test]
    fn a_disk_that_cannot_swap_still_refuses_a_file_that_changed() {
        let (folder, path) = page("written after");
        let swap = left_in_the_swap(&folder, &path, "ours");
        let draft = Draft::beside(folder.path(), &path);
        let answer = draft.replace_without_a_swap(&swap);
        assert!(matches!(answer, Err(Error::Changed { .. })));
        fs::write(&path, OLD).unwrap();
        fs::write(&swap.place, OURS).unwrap();
        draft.replace_without_a_swap(&swap).unwrap();
        assert_eq!(fs::read(&path).unwrap(), OURS);
        fs::write(&swap.place, "newer").unwrap();
        assert!(draft.create_without_a_swap(&swap.place).is_err());
        assert_eq!(fs::read(&path).unwrap(), OURS);
    }
}
