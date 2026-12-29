Writes ordinary files, such as text files the person also opens in other programs, without losing what someone else saved.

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
- **Programs that use this package write one at a time in each folder.** A write waits up to 10 seconds for its turn, and then answers `FolderInUse`. Reading never waits.
- **Permissions, Finder tags, and the creation date stay.** A link stays a link, and the file it points to is the one that changes.
- **Writing the same content doesn't touch the file**, not even its date.
- **A read-only or locked file is refused**, and stays as it was.

A write takes about half a millisecond for a few pages of text, and about 5 ms more if the file was saved an instant before. Even so, call it off the thread that draws the screen, because a disk can take much longer.

During a write, a hidden file whose name ends in `.rookery-draft` appears in the folder. If the program ends in the middle, it stays there until the next write to the same file. A program that lists the folder should ignore it.

# When another editor saves at the same time

Another editor doesn't wait for its turn. If it saves in the middle of a write, its version stays in place, and `write` answers `Changed`. For an instant, the file may show what the app was writing.

There are two cases in which what the other editor saved can be lost:

- **It keeps the file open and only later writes over it**, instead of replacing the file. Between opening and writing, nobody can tell that it's going to save. Most editors replace the file, or empty it as they open it, and both are noticed.
- **The disk can't swap two files in a single step**, as some external and network disks can't. The content is checked right before the file is replaced, but there is an instant between the two.
