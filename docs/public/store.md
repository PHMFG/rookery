Stores, organizes, searches, backs up, checks, and repairs the files of a library, with undo.

A library is a folder:

| Name | What it holds |
| :- | :- |
| `rookery.db` | Items, folders, tags, versions, history, and the data of each app |
| `thumbnails.db` | 256 px thumbnails and the visual signature of each one. If it's deleted, it can be rebuilt |
| `originals/` | The files, intact and read-only, with the fingerprint in the name |
| `apps/` | One folder for each app to keep what belongs only to it |
| `backups/` | The database from each of the last seven days and from before each major change. It also keeps any original that turned up altered |

`Library` writes. `Reader` only reads, and each thread opens its own. If you need to hand one to several threads, as with the `TileSource` of the mosaic, put the `Reader` in a `Mutex`. Several programs can use the same folder at the same time.

# Open

`open` never creates a new library: if the folder was moved or the disk was removed, it returns `Error::LibraryNotFound`, and the app asks for the new path. `open_or_create` is for the first time, and it refuses a folder that already has other files. If the database is gone or empty and the library has been used before, both return `Error::LostDatabase`, and nothing is written: opening it that way would start a new library on top of the old one. One sign of use is enough, such as an original, a backup, the folder of an app, or the thumbnails. Show the error and let the person decide with `rookery repair`, which goes back to the best backup. The `path` in `LostDatabase` is that of the `rookery.db` file, not of the folder.

The same can happen with the library already open, when a cleaning or syncing program touches the folder. Every write looks at the database on disk before it starts and after it finishes, so nothing is reported as saved when it wasn't:

| Error | What happened | What to do |
| :- | :- | :- |
| `LostDatabase` | `rookery.db` was deleted | Show the error and stop writing. The advice above applies |
| `LostJournal` | `rookery.db-wal`, the journal that holds the newest changes, was deleted | Show the error, stop writing, drop the `Library`, every `Reader`, and the `Watcher`, and open the library again. The `example.md` guide shows the whole path. Then check what is in it, because the last changes may be missing |
| `ReplacedDatabase` | Another file took the place of `rookery.db` | Show the error, drop the `Library` and every `Reader`, and open the library again |
| `LibraryNotFound` | The whole folder was moved, or the disk was removed | Ask for the new path |

The changes made before `LostJournal` are saved when an open `Library` or a waiting `Watcher` notices that the journal is gone: it puts a complete copy of the journal back in the folder, and doesn't touch the database. After that, they're safe even if the app crashes. A `Reader` doesn't look, so an app with only a `Reader` open saves them when it drops the `Reader`.

If every program ends by force before that, the next one to open the library brings the changes back. While the library is open, `kept.journal` is a second name for the same journal, so deleting `rookery.db-wal` doesn't delete what is in it. It takes no extra space, and it goes away when the last program closes the library. Before it brings the changes back, it copies the database to `backups/`, with a name that starts with `damaged-`. There are three cases in which they don't come back:

- **The disk has no second names**, such as exFAT and FAT32.
- **Both files were deleted**, `rookery.db-wal` and `kept.journal`.
- **Another program, such as a database tool, opened `rookery.db`** after the journal was deleted and before the library was opened again. The journal may then go to `backups/`, with a name that starts with `replaced-`.

After `LostJournal` and `ReplacedDatabase`, nobody opens the library again while someone still has it open as it was before. `Library::open`, `Reader::open`, and `Reader::watcher` answer the same error, in every program, until the last `Library`, `Reader`, and `Watcher` from before is dropped. Otherwise, the old and the new would write over each other and damage the database. A program that was closed by force doesn't count. The error can take up to two seconds to come, because a `Watcher` may still be saving the changes, or another program may be closing. In that time, openings wait one at a time: don't open the library on the thread of the screen, nor several times at once.

An opening waits for whoever is opening or closing the library at the same moment. While someone else opens it, that's up to about 20 seconds, and then the answer is `LibraryInUse`. `check` waits for the same time. With a very busy disk, a healthy library can rarely answer `LostJournal`, when someone else is held for more than about 2 seconds while closing it. Nothing is lost, and trying again works.

When the library opens again after `ReplacedDatabase`, the new database is used as it came. The journal of the old one goes to `backups/`, with a name that starts with `replaced-`, because SQLite would write it over the new database and damage it. A program that writes inside `rookery.db`, without changing the file for another, isn't noticed. To go back to a backup, use `restore`.

A library copied while it had a journal, and a copy in which someone then changed `rookery.db` for another, look the same. So the first time such a copy is opened, `rookery.db` as it came is saved in `backups/`, with a name that starts with `damaged-`, and only then the journal is used. If the library opens with content you didn't expect, the database that was put there is in that file. This happens once in each copy, and takes no extra space on APFS. On exFAT and FAT32, it takes the size of the database.

Whoever gets this advice needs the `rookery` program, which doesn't come with the app. The command line guide shows how to install it. If the people who use your app don't use the terminal, offer the repair on screen, with `repair`.

A library in an old format is updated when it's opened, and the database is backed up first. That backup is never deleted or replaced by another. With `Author::maintenance`, the library isn't updated, and the result is `Error::OutdatedFormat`.

A library made by a test version of Rookery, before `v0.3.0`, doesn't open: every function that takes the folder returns `Error::MadeByTestVersion`, without creating, changing, or deleting any file in it. `restore` refuses a backup from those versions in the same way. To see what is in one, use a program made with `v0.2.0`.

`UserSettings::remember` records where the library is, so that the command line tools and the other apps can find it without asking. `UserSettings::library` reads that record. It's kept in `~/Library/Application Support/Rookery`, the same place for every app. In tests, use `UserSettings::at` with a temporary folder.

Open with the full path. With a relative path, such as `./library`, the paths of the originals come out relative too. `std::path::absolute` solves that.

The `Author` says which app is making changes and through what, the screen or the terminal. It appears in the history.

```no_run
use rookery_store::{UserSettings, Author, Library};

let author = Author::screen("gallery");
let library = Library::open_or_create("/path/to/library", author)?;
if let Some(settings) = UserSettings::for_user() {
    settings.remember(library.id(), library.folder())?;
}
# Ok::<(), rookery_store::Error>(())
```

# Add

```no_run
# use rookery_store::{Author, Library, Error};
# let mut library = Library::open("/path", Author::screen("gallery"))?;
let added = library.add("cat.png".as_ref())?;
let path = library.original_path(added.item())?;
# Ok::<(), Error>(())
```

`add` always creates an item, and `item()` is always the new item:

| Result | What happened |
| :- | :- |
| `Added::New` | The content wasn't in the library |
| `Added::Duplicate` | The same content was already there, even if only in the Trash or in an old version. The new item has its own name, folders, and tags, uses the original that already existed, and takes no more space |

Use `Duplicate` to tell the person. For what to do with the two items, see "Find and merge duplicates".

Copying and scaling down images is the slow part. To add many of them, call `Library::prepare` on several threads and pass the result to `add_prepared`, which writes everything at once. The library must already exist: the first time, call `open_or_create` before `prepare`.

```no_run
# use rookery_store::{Author, Library, Error, PreparedFile};
# let folder = "/path";
use std::path::PathBuf;

use rookery_store::in_parallel;

let photos: Vec<PathBuf> = vec!["one.jpg".into(), "two.jpg".into()];
let progress = |done, total| println!("{done} of {total}");
let results = in_parallel(&photos, &progress, |photo| {
    Library::prepare(folder.as_ref(), photo)
});
let prepared: Vec<PreparedFile> = results.into_iter().filter_map(Result::ok).collect();
let without_image = prepared.iter().filter(|photo| !photo.has_thumbnail()).count();
let mut library = Library::open(folder, Author::screen("gallery"))?;
library.add_prepared(&prepared)?;
# Ok::<(), Error>(())
```

`in_parallel` splits a list across the cores of the Mac and returns the results in the same order. `has_thumbnail` says whether a preview could be drawn. The file types that have a preview are listed in the `rookery-preview` guide.

A pasted or downloaded image isn't on disk yet. `add_bytes` takes what is in memory and the name the item should have, with the extension, which says what kind of file it is:

```no_run
# use rookery_store::{Author, Library, Error};
# let mut library = Library::open("/path", Author::screen("gallery"))?;
# let pasted: Vec<u8> = Vec::new();
let added = library.add_bytes("Pasted image.png", &pasted)?;
# Ok::<(), Error>(())
```

It works as `add` does, and answers the same: the original is whole or isn't there, content that is already in the library takes no more space, and `undo` takes the item out. You don't need a temporary file. A name with no letters returns `Error::EmptyName`. The name can come from a web page and hold a path, such as `../x.png`. The original always stays inside the library, but clean the name before you use it as the path of a file, such as when exporting. `prepare_bytes` is the `prepare` of what is in memory, for `add_prepared` or `replace_content`. The `example.md` guide does it with what was copied, and `format_day` writes the day, to use in the name.

The original never changes. An edit goes in with `replace_content`, which keeps the previous version.

If the original of a file is missing or was altered, adding the file again puts the original back in every item that uses it.

# Organize and undo

```no_run
# use rookery_store::{Author, Rating, Library, Error};
# let mut library = Library::open("/path", Author::screen("gallery"))?;
# let item = library.add("cat.png".as_ref())?.item();
let folder = library.create_folder("Trip", None)?;
library.add_to_folder(&[item], folder)?;
library.add_tags(&[item], &["cat", "street"])?;
library.set_rating(&[item], Rating::MAX)?;
library.undo()?;
library.redo()?;
# Ok::<(), Error>(())
```

| Subject | Functions |
| :- | :- |
| Item | `rename`, `rename_many`, `set_note`, `set_rating`, `set_source_url` |
| Tag | `add_tags`, `remove_tag`, `rename_tag`, which merges two tags when the new name already exists |
| Folder | `create_folder`, `rename_folder`, `move_folder`, `delete_folder`, `restore_folder`, `add_to_folder`, `remove_from_folder` |
| Saved search | `save_query`, `delete_query` |

`Reader::folders` returns all folders in a single list. `parent` says which folder each one is inside, and `items` how many it holds directly, not counting the Trash. To show what a folder contains, search with `Rule::Folder`, which also brings what's in the folders inside it. For the number next to the name to match that, use `count` with the same rule. The list comes in alphabetical order, not as a tree. Two folders can have the same name: `create_folder` doesn't merge them. The identifiers of an item's folders are in `ItemDetails`, under `folders`.

To bring in a folder from disk without repeating one that already exists, look for it first with `find_folder`:

```
# use rookery_store::{Author, Library, Error, FolderId};
# let root = tempfile::tempdir().expect("the temporary folder is writable");
# let mut library = Library::open_or_create(root.path(), Author::screen("gallery"))?;
fn bring_in(library: &mut Library, name: &str) -> Result<FolderId, Error> {
    match library.reader()?.find_folder(name, None)? {
        Some(folder) => Ok(folder),
        None => library.create_folder(name, None),
    }
}

let from_finder = "Fe\u{301}rias  2026";
let first = bring_in(&mut library, from_finder)?;
assert_eq!(bring_in(&mut library, from_finder)?, first);
assert_eq!(library.reader()?.folders()?.len(), 1);
# Ok::<(), Error>(())
```

Don't compare the name on disk with the one from `folders`: `create_folder` collapses repeated spaces and writes each accented letter as a single character, and the Finder may store the letter and the accent separately. `find_folder` follows the same rule. Accents and capitals count: "Avó" doesn't find "Avô", or "avó". The second value says which folder to look inside, and `None` means outside all of them. A deleted folder doesn't show up. If there are two equal ones, you get the older one. Looking and creating are two calls: if two apps bring in the same folder at the same instant, two can still be created.

`delete_folder` takes the folders inside it along, and never the items: they stay in the library and in the other folders they were in. `restore_folder` brings back the folder, the ones that went with it, and the items of each:

```
# use rookery_store::{Author, Library, Error};
# let root = tempfile::tempdir().expect("the temporary folder is writable");
# let photo = root.path().join("beach.txt");
# std::fs::write(&photo, "beach").expect("the temporary folder is writable");
# let mut library = Library::open_or_create(root.path().join("b"), Author::screen("gallery"))?;
# let item = library.add(&photo)?.item();
let trip = library.create_folder("Trip", None)?;
let beach = library.create_folder("Beach", Some(trip))?;
library.add_to_folder(&[item], beach)?;

library.delete_folder(trip)?;
let reader = library.reader()?;
assert!(reader.folders()?.is_empty());
assert_eq!(reader.total()?, 1);

library.restore_folder(trip)?;
assert_eq!(reader.folders()?.len(), 2);
assert_eq!(reader.details(item)?.folders, [beach]);
# Ok::<(), Error>(())
```

Tags that differ only in capitals are the same tag, and tags that differ in accents aren't: "Rua" and "rua" are merged, "avo" and "avó" aren't.

`Rating::new` accepts 0 to 5, and `stars` returns the number.

To give each item its own name, use `rename_many`. If a name is empty or an item doesn't exist, none of them changes:

```no_run
# use rookery_store::{Author, Library, Query, Error, OperationKind};
# let mut library = Library::open("/path", Author::screen("gallery"))?;
# let items = library.reader()?.item_ids(&Query::default())?;
let names: Vec<_> = items
    .iter()
    .zip(1..)
    .map(|(item, number)| (*item, format!("Trip {number:03}.jpg")))
    .collect();
library.rename_many(&names)?;
assert_eq!(library.undo()?, OperationKind::Rename);
# Ok::<(), Error>(())
```

The name is saved as written, with or without the extension, but with no spaces at the start or end and no repeated spaces. The stored file doesn't change, and neither does the `format`. Two items can have the same name. If the same item comes twice, the last name wins.

Each call is a single operation, even with many items, and one `undo` reverses all of it. `undo` always reverses the last operation, so use it for ⌘Z. The "Undo" button of a notice needs the opposite function with the same items, because the person may have done something else before clicking. An app only undoes what it did itself. If another app changed the same thing afterward, the result is `Error::ChangedSince`, and nothing is changed: this applies to the same field of an item, to a folder that gained content, and to a new item that someone has already organized. The next `undo` tries the operation before that one.

Undoing a new tag removes only the links made then. If another app has also used the tag, it stays. A new operation discards whatever could be redone. `repair` isn't covered by `undo`: to go back, use the backup it made.

`with_effect(Effect::DryRun)` does everything the same way and writes nothing.

# Search

```no_run
# use rookery_store::{Error, Reader};
use rookery_store::{Query, Rule, FileKind};

let reader = Reader::open("/path/to/library")?;
let cats = Query::default()
    .with(Rule::Text("cat".into()))
    .with(Rule::FileKind(FileKind::Image));
let how_many = reader.count(&cats)?;
let entries = reader.find(&cats)?;
# Ok::<(), Error>(())
```

Text is searched in names, tags, notes, and annotations, in any part of a word, ignoring accents and capitals. All rules apply together, or any one of them with `Combine::Any`. `save_query` saves the same `Query` so that it becomes a folder that fills itself, and `saved_queries` returns the ones this app understands. One made by a newer app is kept and left out of the list.

`ItemEntry` is small, so that a hundred thousand fit in memory, and carries only what the mosaic draws: `sequence`, `width`, `height`, `color`, `kind`, and `condition`. The `sequence` is of type `Sequence`, and you use it to ask for the thumbnail and the identifier. An item with no image has zero width and height. To build your own list without holding this whole one in memory too, use `for_each`, which hands you one `ItemEntry` at a time. The rest comes when you need it:

```no_run
# use rookery_store::{Query, Error, Reader};
# let reader = Reader::open("/path")?;
# let entries = reader.find(&Query::default())?;
if let Some(entry) = entries.first() {
    let image = reader.thumbnail(entry.sequence)?;
    let item = reader.item_id(entry.sequence)?;
    let details = reader.details(item)?;
    println!("{}, {} tags", details.name, details.tags.len());
}
# Ok::<(), Error>(())
```

`ItemDetails` is read one item at a time. To show the name, the format, and the file size of a whole list, read them along with it:

```no_run
# use rookery_store::{Query, Error, Reader};
# let reader = Reader::open("/path")?;
let (entries, names) = reader.find_with_names(&Query::default())?;
for index in 0..entries.len() {
    let (name, format, bytes) = (names.name(index), names.format(index), names.bytes(index));
    println!("{name} ({format}), {bytes} bytes");
}

let first_ten = entries.iter().take(10).map(|entry| entry.sequence);
let names = reader.names(first_ten)?;
assert!(names.total() <= 10);
# Ok::<(), Error>(())
```

`Names` follows the order of the list. `name` includes the extension, as in `cat.png`, and `format` is the extension alone, as in `png`. `bytes` is the size of the file. `names` is for a list that came from somewhere else, such as the results of a search by meaning. An item that was deleted permanently between the two reads gets an empty name and zero bytes, and the others stay where they are. Measured with 100,000 items: the names and the sizes take 7 MB, and `find_with_names` takes as long as `find`.

| To find out | Function |
| :- | :- |
| The identifiers of a search, in order | `item_ids` |
| The entry of one item, or of several at once | `entry`, `entries_for` |
| Who uses an item | `usages` |
| The annotations pinned to the image | `annotations` |
| The tags that any item has, with how many items each has outside the Trash. A tag whose items are all in the Trash shows zero | `tags` |
| What was done, by which app, and when | `history` |
| The size, file types, and apps of the library | `summary` |

`fold_text` removes accents and capitals the same way the search does. `FileKind::from_extension` says whether a file is an image, video, font, and so on. `Period::parse` understands `today`, `2026-12`, or `2026-12-22` in the time zone of the Mac, and `format_day` does the reverse.

# Annotate a spot on an image

The note, from `set_note`, applies to the whole item. An annotation is pinned to a spot:

```no_run
# use rookery_store::{Author, Library, Error};
use rookery_store::Spot;

# let mut library = Library::open("/path", Author::screen("gallery"))?;
# let photo = library.add("beach.jpg".as_ref())?.item();
let (click, origin, size) = ((420.0, 310.0), (100.0, 50.0), (800.0, 600.0));
let spot = Spot::new((click.0 - origin.0) / size.0, (click.1 - origin.1) / size.1);
if let Some(spot) = spot {
    let annotation = library.create_annotation(photo, spot, "Brighten the sky")?;
    library.edit_annotation(annotation, "Brighten only the sky")?;
}
for annotation in library.reader()?.annotations(photo)? {
    let x = origin.0 + annotation.point.x() * size.0;
    let y = origin.1 + annotation.point.y() * size.1;
    println!("{} at {x}, {y}", annotation.text);
}
# Ok::<(), Error>(())
```

A `Spot` is relative to the image: `(0, 0)` is the top left corner, and `(1, 1)` the bottom right one. To save, divide by the size of the image on screen; to show, multiply. That way the annotation stays in the same place at any zoom. Outside the image, `Spot::new` returns `None`.

| To | Function |
| :- | :- |
| Write at a spot | `create_annotation`, which returns the `AnnotationId` |
| Change the text | `edit_annotation` |
| Move to another spot | `move_annotation` |
| Remove | `delete_annotation` |
| Read the ones of an item, from oldest to newest | `annotations`, or the `annotations` field of `ItemDetails` |

Each call is one operation, and one `undo` reverses it. While dragging, call `move_annotation` only when the person lets go, or each step becomes an operation. Empty text is refused with `Error::EmptyAnnotation`: if the person erases everything, call `delete_annotation`.

The original file doesn't change. The annotation goes along with the item: it stays at the same spot when `replace_content` puts in another version, and it disappears only when the item is deleted permanently.

# Find and merge duplicates

```no_run
# use rookery_store::{Author, Library, Error};
use rookery_store::Similarity;

# let mut library = Library::open("/path", Author::screen("gallery"))?;
library.prepare_duplicates(&|done, total| println!("{done} of {total}"))?;
let reader = library.reader()?;
for group in reader.duplicates()? {
    let what = match group.similarity {
        Similarity::Identical => "the same file",
        Similarity::Similar => "the same image, in different files",
    };
    println!("{} items with {what}", group.items.len());
}
# Ok::<(), Error>(())
```

`Identical` means items with the same file, of any kind. `Similar` means images that look the same in different files, such as a photo and the smaller copy that came back from a chat. A group of similar items can also include items with the same file. The Trash is left out.

The `items` come from the largest image to the smallest and, at the same size, from the oldest item to the newest. The first one is usually the one worth keeping. Groups with newer items come first.

The visual signature is computed when a file is added. `prepare_duplicates` computes the missing ones, from the thumbnails, and returns how many it did: it's for a library made by an earlier version. When everything is up to date, it returns right away. Both functions read the whole library, so call them off the thread that draws the screen. If the thumbnails file is damaged, the library still opens, but `duplicates` may show only the `Identical` ones, and `prepare_duplicates` returns `Error::Database`. `rookery repair` rebuilds that file from the originals.

**`Similar` is a suggestion.** A photo that was rotated, cropped, or has other proportions isn't found. Two photos of the same scene taken one after the other almost always stay apart, but can fall in the same group if the camera didn't move, and so can smooth textures of the same color. Show the images and wait for the person to choose. Nothing is merged without a call to `merge_duplicates`.

To find images with a similar subject, rather than copies, use `similar`, from `rookery-search`.

```no_run
# use rookery_store::{Author, Library, Error, ItemId};
# let mut library = Library::open("/path", Author::screen("gallery"))?;
# let chosen: Vec<ItemId> = Vec::new();
if let Some(keep) = chosen.first() {
    library.merge_duplicates(*keep, &chosen)?;
}
library.undo()?;
# Ok::<(), Error>(())
```

`merge_duplicates` keeps the first item and moves the others to the Trash. The one that stays can also be in the list: it's ignored there. What it gains:

| Data | How it's combined |
| :- | :- |
| Folders and tags | Those of all of them |
| Annotations | Those of all of them, at the same spots, without repeats |
| Note | Each one's note, one below the other. A note that's already whole inside another isn't repeated |
| Rating | The highest |
| Source URL | Its own. If it's empty, the other item's |

The name doesn't change. It's a single operation, and one `undo` returns them all to how they were. If another app changed one of the items after that, `redo` returns `Error::ChangedSince` and nothing changes: call `merge_duplicates` again, to bring along what it wrote too. If an item is already in the Trash, the result is `Error::ItemNotFound` and nothing changes. A document that uses an item that left keeps pointing to it: check the `usages` first, as in "Know who uses an item".

# Know what others changed

```no_run
# use rookery_store::{Error, Reader};
use std::time::Duration;

let reader = Reader::open("/path/to/library")?;
let mut watcher = reader.watcher()?;
let mut seen = reader.last_change()?;
while watcher.wait(Duration::from_secs(60))? {
    for change in reader.changes_since(seen)? {
        seen = change.number;
    }
}
# Ok::<(), Error>(())
```

A `Watcher` sleeps until someone writes and uses almost no processor time while it waits. Use it on a separate thread. The `example.md` guide shows how to connect it to the screen.

To end the wait before its limit, such as when the app quits, use a `Stopper`, from any thread:

```no_run
# use rookery_store::{Error, Reader};
use std::time::Duration;

# let mut watcher = Reader::open("/path/to/library")?.watcher()?;
let stopper = watcher.stopper();
let from_outside = stopper.clone();
std::thread::spawn(move || {
    while !stopper.is_stopped() && watcher.wait(Duration::from_secs(60)).is_ok() {}
});
from_outside.stop();
# Ok::<(), Error>(())
```

After `stop`, `wait` returns `Ok(false)` at once, every time, so check `is_stopped` before waiting again.

After a restore, a `ChangeKind::RolledBack` change appears: read everything again.

# Data for each app

`set_data`, `delete_data`, and `app_folder` reach only the data of the app that opened the library. `data` reads the data of any app. None of this goes into the history or into `undo`. The `cli.md` guide uses both so that the terminal knows what's selected in the window.

Use it to remember what the person chose, such as the view of each folder. Give each choice its own key, and store a word of your own instead of a number, so the value still makes sense in the next version of the app:

```
# use rookery_store::{Author, Library};
# let place = tempfile::tempdir()?;
# let mut library = Library::open_or_create(place.path(), Author::screen("gallery"))?;
let folder = library.create_folder("Trips", None)?;
let key = format!("view of {folder}");
library.set_data(&key, b"grid")?;

let view = match library.reader()?.data("gallery", &key)?.as_deref() {
    Some(b"grid") => "grid",
    Some(b"list") => "list",
    _ => "mosaic",
};
assert_eq!(view, "grid");
# Ok::<(), Box<dyn std::error::Error>>(())
```

The first argument of `data` is the name given to `Author`. A key that was never stored returns `None`, so the folder opens in the usual view.

# Know who uses an item

A document that shows an item, such as a page with a photo, tells the library. Keep the identifier of the item in the document: it doesn't change when the item gets another name, folder, or content.

```no_run
# use rookery_store::{Author, Library, Error};
# let mut library = Library::open("/path", Author::screen("notebook"))?;
# let photo = library.add("cat.png".as_ref())?.item();
library.set_usages("Trip.md", &[photo])?;
let usages = library.reader()?.usages(photo)?;
for usage in &usages {
    println!("{} uses it in {}", usage.app, usage.document);
}
# Ok::<(), Error>(())
```

`set_usages` takes all the items the document uses now and replaces its previous list. Call it again when the document changes, and with an empty list when the document is deleted. `ItemDetails` also carries the `usages`: check them before moving an item to the Trash, to warn the person. The Trash never permanently deletes an item that's in use.

When a document gets another name, or is deleted outside the app, tell the library too. Otherwise its items stay in use by a document that is gone, and the Trash keeps them forever:

```no_run
# use rookery_store::{Author, Library, Error};
# let mut library = Library::open("/path", Author::screen("notebook"))?;
# let pages = std::path::Path::new("/pages");
library.rename_document("Trip.md", "Trip to the coast.md")?;

if pages.try_exists()? {
    for document in library.reader()?.documents_of("notebook")? {
        if !pages.join(&document).try_exists()? {
            library.set_usages(&document, &[])?;
        }
    }
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

- `rename_document` changes the document in a single write, whole or not at all. If the document has no items, nothing happens. If the new name already had items, they stay in use too, until the next `set_usages`.
- `documents_of` lists the documents of an app that use at least one item, in the order of their names. The argument is the name given to `Author`.
- Clear the list of a document only when you know it was deleted. With the disk of the documents disconnected, every one of them seems to be gone, and the Trash could then delete images they still show. That's why the example checks the folder first.
- Neither one enters the history: `undo` doesn't change what a document uses.

# Delete

`move_to_trash` and `restore_from_trash` don't touch the files. If an item in the list is already where it should end up, the result is `Error::ItemNotFound` and no item changes: read the list again and try with what's left. `empty_trash(TRASH_RETENTION)` permanently deletes what has been there for more than 30 days and isn't used by anyone. If a file can't be deleted, the next cleanup tries again, and a repair doesn't bring it back. What can still be undone from the last 30 days is still kept, unless the whole item was deleted.

# Back up, check, and repair

```no_run
# use rookery_store::{Library, Error};
use rookery_store::{Author, Effect, CheckDepth, repair, check};

let folder = "/path/to/library".as_ref();
let report = check(folder, CheckDepth::Full, &|_, _| {})?;
if !report.is_ok() {
    let plan = repair(folder, Author::terminal("rookery"), Effect::DryRun, &|_, _| {})?;
    let done = repair(folder, Author::terminal("rookery"), Effect::Apply, &|_, _| {})?;
}
# Ok::<(), Error>(())
```

`check` changes nothing and works with the apps open. `repair` requires the apps to be closed, backs up the database, and only then makes changes. A file with no record comes back as an item, in the folder `Recovered`. A lost original is marked, and comes back from a backup or when the same file is added again. Whatever couldn't be read or removed is listed in `remaining`. Shortcuts inside `originals/` are ignored.

An original that exists but can't be read now, for lack of permission or because of a disk error, isn't treated as altered or missing. `check` returns `Problem::UnreadableOriginal`, with the `path` and the `reason`, and `repair` doesn't mark the item. Show the reason to the person, and check again after fixing it.

Only what SQLite confirms counts as damaged. If the database, the thumbnails, or a backup are in use by another program or without permission, `check` and `repair` return the error, and nothing is deleted or replaced.

Damaged thumbnails are rebuilt from the files. The old ones go to `backups/` if the original of any photo is missing or can't be read now, or if the database also had to be replaced, because they may be the only image left. The path is in `set_aside_thumbnails`. When it's opened, a library with a damaged thumbnails header also puts them in `backups/`.

If the program was force quit while it was creating the library, the check says `OutdatedFormat { version: 0 }`. That isn't damage: opening again or repairing finishes the creation.

When the database comes back from a backup, there may be a leftover thumbnail of a photo it no longer knows about. If the original is in the folder, the photo goes back to `Recovered` with the thumbnail it already had. If it isn't, `repair` saves the thumbnail as an image in a folder inside `backups/`, and `rescued_thumbnails` says where they are and how many. Show this to the person: it may be all that's left of the photo.

`RestartedEmpty` warns that the database is new and has nothing in it, but `backups/` holds an earlier backup with content. Content means an item, folder, tag, saved search, annotation, or app data, even in the Trash. `repair` goes back to that backup and keeps the empty database.

`recovery` says where the database came from when `repair` has to replace it. `Recovery::Backup` is the newest backup with content, with its date and number of items: empty ones are skipped. `Recovery::EmptyBackup` and `Recovery::NewDatabase` say that there was nowhere to bring folders, tags, and names from, and the files go into the folder `Recovered`. Show this to the person. With `Effect::DryRun`, `recovery` says what would happen.

`Reader::backup_from_another_library` finds that same backup when the database already has new things in it, and says when it's from and how many items it has. It's only a notice, not a problem: the check still has nothing to report, and `repair` doesn't replace the database. Show the date and the number, and let the person choose. `restore` replaces the current database with that backup and saves the current one first.

`is_repairable` says whether a problem can be fixed automatically. `Author::maintenance` marks in the history what was done by a maintenance tool. `in_use` says whether any program has the library open.

`rebuild_thumbnails` and `rebuild_text_index` recreate, from the files, what can be recreated.

`back_up_today` backs up the database once a day and keeps the seven newest backups. It only deletes backups of this same library: if the database started over, the earlier ones stay. If all seven are empty, the last one with content also stays. `back_up_to` makes a complete library in another folder and checks every copied file. The database appears only at the end, so an interrupted backup doesn't open, and asking again for the same folder continues where it stopped.

`restore` goes back to a full backup or to the database of a given day. First, it saves in `backups/` the current database and the folder of each app it's going to replace. `CopySummary` counts the files that were missing and the ones that were altered.

If a newer version of Rookery made or updated the library, `restore`, `repair`, `rebuild_thumbnails`, and `rebuild_text_index` return `Error::AppTooOld` and change nothing, also with `Effect::DryRun`. This includes a newer format that this version can still open, because what they write could leave out what only the newer version knows. Use an up-to-date app. A library with its database damaged, empty, or missing can still be restored or repaired. If the database is damaged but its version can be read, the version counts. `require_known_format` gives the same answer without opening the library: `Library::open` records the visit of the app, so call it first when nothing may be written.

# When something goes wrong

Every `Error`, when displayed, says what happened and what to do. To show the two in separate places, use `what_happened`, which returns a `String`, and `next_step`, which returns a fixed text:

```
use rookery_store::Error;

let error = Error::LibraryInUse;
assert_eq!(error.what_happened(), "another program is using the library");
assert_eq!(error.next_step(), "quit the apps and try again");
```
