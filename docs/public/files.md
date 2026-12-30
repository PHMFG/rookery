Writes ordinary files, such as text files the person also opens in other programs, without losing what someone else saved, and follows what changes in a folder.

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

A `Revision` comes from `read`, and also from the last `write`, so an app that saves many times doesn't have to read again. It stands for the content, not for the date: a file saved again with the same content is still the same revision.

After `Changed`, nothing was written. Read the file, redo the edit over the new content, and write again. For an edit that doesn't depend on the rest of the file, such as adding a line, a loop is enough.

To show an error on screen, `what_happened` says what went wrong, and `next_step` what the person can do.

# What a write does

- **The file is replaced whole.** If the program ends in the middle, what stays is the old file or the new one, never a part.
- **Programs that use this package write one at a time in each folder.** A write waits up to 10 seconds for its turn, and then answers `FolderInUse`. Reading never waits. Some network disks have no locks, and there the programs don't take turns.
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
