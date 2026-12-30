Writes ordinary files, such as text files the person also opens in other programs, without losing what someone else saved, follows what changes in a folder, and keeps versions, undo, and a Trash.

A library of `rookery-store` doesn't use this package: it takes care of its own files.

```
use rookery_files::{Error, Expected, read, write};

# let folder = tempfile::tempdir()?;
let path = folder.path().join("recipe.md");
write(&path, b"Eggs", Expected::Absent)?;

let recipe = read(&path)?;
let text = [&recipe.bytes[..], b" and flour"].concat();
match write(&path, &text, Expected::Revision(recipe.revision)) {
    Ok(_revision) => println!("saved"),
    Err(Error::Changed { .. }) => println!("read it again, and redo the edit over what is there now"),
    Err(error) => println!("{error}"),
}
# assert_eq!(read(&path)?.bytes, b"Eggs and flour");
# Ok::<(), Box<dyn std::error::Error>>(())
```

Every write says what the app expects to find:

| `Expected` | When to use it | When it answers `Changed` |
| :- | :- | :- |
| `Absent` | To create a file | If something with that name is already there |
| `Revision` | To replace the content that was read | If the content is another one, or the file is gone |

A `Revision` comes from `read`, and also from the last `write`, so an app that saves many times doesn't have to read again. `Revision::of` computes the one of any content. It stands for the content, not for the date: a file saved again with the same content is still the same revision.

After `Changed`, nothing was written. Read the file, redo the edit over the new content, and write again. For an edit that doesn't depend on the rest of the file, such as adding a line, a loop is enough.

To show an error on screen, `what_happened` says what went wrong, and `next_step` what the person can do.

# What a write does

- **The file is replaced whole.** If the program ends in the middle, what stays is the old file or the new one, never a part.
- **Programs that use this package write one at a time in each folder.** A write waits up to 10 seconds for its turn, and then answers `FolderInUse`. Reading never waits. Some network disks have no locks. There, only the threads of one program take turns: if two programs write to the same file at the same moment, both can get `Ok`, and one of the writes can disappear.
- **Permissions, Finder tags, and the creation date stay.** A link stays a link, and the file it points to is the one that changes. If the same file has two names, as a hard link does, only the name given to `write` gets the new content.
- **Writing the same content doesn't touch the file**, not even its date.
- **A read-only or locked file is refused**, and stays as it was.

A write takes about half a millisecond for a few pages of text, and about 5 ms more if the file was saved an instant before. Even so, call it off the thread that draws the screen, because a disk can take much longer.

During a write, a hidden folder whose name ends in `.rookery-draft` appears beside the file. If the program ends in the middle, it stays there until the next write to the same file, which finishes what was left. A program that lists the folder should ignore it.

# When another editor saves at the same time

Another editor doesn't wait for its turn. If it saves in the middle of a write, its version stays in place, and `write` answers `Changed`. For an instant, the file may show what the app was writing.

If the app ends in that instant, the version of the other editor waits in the hidden folder. The next write to the same file puts it back and answers `Changed`. If someone changed the file in the meantime, it's left beside it, as `recipe (recovered 1).md`.

This is certain when the other editor replaces the file, as most do. There are two cases in which what it saved can be lost:

- **It writes over the file, or at the end of it**, instead of replacing it. Between opening the file and writing in it, nobody can tell that it's going to save. That usually lasts for microseconds: with both aimed at the same instant, on a busy Mac, about 1 in 1,000 was lost. If the editor keeps the file open for longer, the risk grows.
- **The disk can't swap two files in a single step**, as some external and network disks can't. The content is checked right before the file is replaced, but there is an instant between the two.

# Follow a folder

`FolderWatcher` says what changed in a folder and in the folders inside it, no matter which program made the change:

```no_run
use std::time::Duration;

use rookery_files::{Changes, FolderWatcher};

let mut watcher = FolderWatcher::open("/Users/ana/Recipes")?;
let stopper = watcher.stopper();
let following = std::thread::spawn(move || {
    while !watcher.stopper().is_stopped() {
        match watcher.wait(Duration::MAX) {
            Ok(Some(Changes::Paths(paths))) => println!("read these again: {paths:?}"),
            Ok(Some(Changes::WholeFolder)) => println!("read the whole folder again"),
            Ok(None) => {}
            Err(error) => return println!("{error}"),
        }
    }
});
// When the app closes the folder:
stopper.stop();
following.join().expect("the thread doesn't panic");
# Ok::<(), rookery_files::Error>(())
```

`wait` holds the thread until something changes, so give it a thread of its own. The answers:

| Answer | What it means |
| :- | :- |
| `Changes::Paths` | These paths were created, changed, renamed, or deleted. Look at each one on disk to know which |
| `Changes::WholeFolder` | macOS lost part of the changes, which happens when thousands of files change at once. List the whole folder again |
| `None` | The time is over, or a `Stopper` ended the wait |
| `Error::FolderGone` | The folder was moved, deleted, or replaced by another one. It comes in about a second. Open another `FolderWatcher` in the new place |

- **Open the `FolderWatcher` first, and list the folder after.** That way, a change made in between isn't lost.
- **A path can be a folder.** When a whole folder comes in, goes out, or changes its name, macOS mentions only the folder, and not the files inside it.
- **The app's own writes arrive too.** To tell them apart, compare the `Revision` of the file with the one `write` returned.
- **A path may arrive with nothing new in it**, such as when a file was saved with the same content. The paths start the way the folder was given to `open`, even if it goes through a link.

A change arrives in about 25 ms, with 5,000 files in the folder. Changes that come together are delivered together, at most 200 ms after the first one. Waiting doesn't use the processor.

# Keep versions, undo, and use the Trash

`History` takes care of the files of one folder. The app says where to keep the versions, which can be a hidden folder inside the same one:

```
use rookery_files::{Expected, History};

# let folder = tempfile::tempdir()?;
# let recipes = folder.path();
let mut history = History::open(recipes, recipes.join(".history"))?;
history.write("cake.md", b"Eggs", Expected::Absent, "screen")?;

let eggs = rookery_files::read(recipes.join("cake.md"))?.revision;
history.write("cake.md", b"Flour", Expected::Revision(eggs), "terminal")?;

if let Some(change) = history.last_to_undo("terminal")? {
    history.undo(change.id, "screen")?;
}
assert_eq!(std::fs::read(recipes.join("cake.md"))?, b"Eggs");
# Ok::<(), Box<dyn std::error::Error>>(())
```

The author is any text the app chooses, such as `screen` or `terminal`. Paths can be whole, or start from the folder. A path that leads out of the folder, even through a link, is refused with `Error::OutsideFolder`, and so is the place where the versions are kept.

| Function | What it does |
| :- | :- |
| `write` | Writes like the function `write` above, and keeps the version. It returns `None` if the content was already that one |
| `amend` | Replaces the content of the last change of a file, without creating another one. Use it while the person types, so that each pause doesn't become a version |
| `notice` | Looks at a file that another program may have changed, and keeps what it finds. Call it with the paths of `FolderWatcher` |
| `rename` | Renames or moves a file or a folder. The versions go along |
| `move_to_trash`, `trash`, `restore` | Deletes with a way back. The file comes back to the same place, with its tags and dates |
| `empty_trash` | Deletes for good what has been in the Trash for longer than the time given, together with the versions that only those files had. It returns what it deleted. Nothing is ever deleted unless the app calls it |
| `changes`, `versions` | Every change, or those of one file, from the newest to the oldest |
| `read_version` | The content of a version. To go back to it, `write` it again: the current content stays in the history |
| `last_to_undo`, `undo` | The last change of an author that can still be undone, and undoing any change |

A `Change` says who made it, when, in milliseconds since 1970, and what happened, in `ChangeKind`. When `author` is `None`, it was another program.

# What undo promises

`undo` only acts if the file is as that change left it. If anyone changed, renamed, or deleted it later, the answer is `Changed`, and nothing is written. Undoing is also a change, with `undoes` filled in, so undoing it does the original change again.

`rename` and `restore` never cover a file with the same name: they answer `Changed` too.

# What is good to know about the history

- **Every write looks at the file first.** If another program changed it since the last time, that version is kept too, without an author. Versions saved between two looks aren't seen.
- **A file renamed or moved outside the app loses its past.** It looks like one file that was deleted and another that was created. The old versions stay under the old name.
- **Several programs can use the same history at the same time.** One acts at a time.
- **The versions have to be on the same disk as the files**, because the Trash moves the file itself.
- **`FolderWatcher` also mentions the files of the history**, if they're inside the folder. Skip the paths that start there.
- **Only the person who owns the history can read it.** Every folder that `History` creates is closed to other users of the Mac, even when the files are open to them. Nothing is encrypted or compressed.
- **A history can have been used by a newer version of the app.** What this version doesn't understand stays as it is, and no version is deleted, because a newer change could be using it. A change that a newer version completed can't be amended: the answer is `Changed`. For the same reason, `empty_trash` deletes nothing and answers `UsedByNewerVersion`.
- **Ask about a file that no longer exists with its name written the same way**, with the same capital letters and accents. While the file exists, any way that opens it works.
- **Each different content is kept once.** With 20,000 changes, listing all of them takes about 11 ms, and a write takes about 2 ms.
- **If a program is ended by force**, the file stays whole, in its place or in the Trash. If it happens right between renaming a file and noting it down, the file loses its past, as if it had been renamed outside.
