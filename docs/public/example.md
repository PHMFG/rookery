A whole app in one file: it adds a folder of photos, searches, shows the mosaic, opens the preview, and moves to Trash with a way back.

```bash
cargo run -p rookery --example album -- LIBRARY_FOLDER PHOTO_FOLDER
```

The first folder is created if it does not exist. The second is only read.

# What each part does

| Part | What it shows |
| :- | :- |
| `PhotoList` | How the library items become the `TileSource` that the mosaic asks for |
| `add_folder` | How to add files, only the first time: adding the same file again creates another item, and the reply is `Added::Duplicate`. `Error::LibraryNotFound`, before creating, says that this is the first time. Counting the items does not work, because the count leaves out the Trash. Neither does the history: it leaves out what a newer version wrote. For many files, use `in_parallel`, from the `store.md` guide |
| `PhotoList::selection_of` | How the person's selection stays when the list is read again |
| `enlarge` | How to open the original file and pass the image to the screen |
| `Screen::load` | How to read the database without freezing the screen |
| `Screen::write` | How to change the database from the screen, one write at a time |
| `Screen::offer_undo` | How the "Undo" of the notice puts back the right items |
| `Screen::content` | What appears when nothing was found or something went wrong |
| `Screen::render` | The window frame, the search, the buttons, and what sits on top: the preview and the notices |
| `open` | How to start in the macOS theme and change along with it |
| `window_options` | The title bar that fits the `WindowFrame` |
| `set_up_menu` | The app menu and ⌘Q, which `init` does not set up |

# Read off the thread that draws the screen

Disk, database, and images never run on the thread that draws. The path is always the same:

1. `cx.background_spawn` does the slow work on another thread.
2. `cx.spawn_in` waits for the answer without freezing the screen.
3. `screen.update_in` hands the answer to the screen, with the window in hand. If the window has already closed, it returns an error, and there is nothing to do.

The screen keeps the `Task` in `read_task`. When the person types one more letter, the new `Task` takes the place of the old one, and the old one is canceled. A `Task` that nothing keeps is also canceled: keep it, or call `detach`.

# Keep the focus and the selection

- **Focus:** a shortcut such as ⌘F only reaches the screen if something in it has the focus. When the focused button disappears or is disabled, the focus goes with it, and the shortcuts stop without an error. `cx.on_focus_lost` gives the focus back to the screen.
- **Selection:** `set_source` clears the selection, because the positions have changed. The example keeps the `Sequence` of each selected item, finds where those items are in the new list, and calls `set_selection`. Without this, the person has to select again after each change.

# Write

A read can be canceled, because the next one brings everything again. A write cannot: if the new `Task` took the place of the old one, the earlier change would be lost. That is why `write` keeps the previous `Task` and waits for it before starting. Each write opens the `Library`, changes it, and closes it, so that another app can write too. When it finishes, the screen reads again.

Closing the window cancels the writes still waiting in line. A write that has already started runs to the end.

The "Undo" of a notice calls the opposite function with the same items, such as `restore_from_trash`. `Library::undo` does not work there: it undoes the app's last operation, which may already be a different one when the person clicks.

# Paste an image

⌘V can bring files or an image. Read what was copied with `read_clipboard`, not with GPUI's `read_from_clipboard`, which gives only the text when an image comes together with one, such as its address.

An item is always a file, so the image goes to a temporary file first, with the name the item should have:

```rust,ignore
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{App, ClipboardEntry, Image, Task};
use rookery::store::{Error, ItemId, Library, format_day};
use rookery::ui::read_clipboard;

pub enum Arrival {
    Files(Vec<PathBuf>),
    Image(Image),
}

pub fn copied(cx: &App) -> Task<Option<Arrival>> {
    let reading = read_clipboard(cx);
    cx.background_executor()
        .spawn(async move { reading.await?.into_entries().find_map(arrival) })
}

fn arrival(entry: ClipboardEntry) -> Option<Arrival> {
    match entry {
        ClipboardEntry::ExternalPaths(files) => Some(Arrival::Files(files.paths().to_vec())),
        ClipboardEntry::Image(image) => Some(Arrival::Image(image)),
        ClipboardEntry::String(_) => None,
    }
}

pub fn add_image(library: &mut Library, image: &Image) -> Result<ItemId, Error> {
    let folder = tempfile::tempdir().map_err(|cause| Error::File {
        path: std::env::temp_dir(),
        cause,
    })?;
    let file = folder.path().join(todays_name(image)?);
    std::fs::write(&file, &image.bytes).map_err(|cause| Error::File {
        path: file.clone(),
        cause,
    })?;
    Ok(library.add(&file)?.item())
}

fn todays_name(image: &Image) -> Result<String, Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let day = format_day(now.as_millis() as i64)?;
    Ok(format!("Pasted image {day}.{}", image.format.extension()))
}
```

- **`copied`** runs in the action that answers ⌘V. It reads on another thread, because an image can be large, so wait for it inside `cx.spawn`. The files come first, and then the image. An app that writes text may want the text instead: it's still there, after the image. A spreadsheet, for example, may copy its cells as text and as an image.
- **`add_image`** writes to the disk, so call it on the thread of the other writes. The library keeps its own copy, and the temporary folder disappears at the end of the function. `tempfile` has to be in `Cargo.toml`.
- **The key:** in a text field, ⌘V has to keep pasting text. The `ui.md` guide shows how, in "Built-in keys".

The tests are in `rookery/tests/paste/main.rs`.

# Follow another program

Another app or the command line can change the library while the window is open. The `Watcher` sleeps on another thread until someone writes, and then the screen reads again:

```no_run
use std::path::PathBuf;
use std::time::Duration;

use gpui::{AppContext, Context, Window};
use rookery::store::{Error, Reader, Stopper};

const WAIT_LIMIT: Duration = Duration::from_secs(60);

struct Screen {
    folder: PathBuf,
    reader: Option<Reader>,
    watching: Option<Stopper>,
    lost: Option<String>,
}

impl Screen {
    fn stop_when_the_app_quits(cx: &mut Context<Self>) {
        cx.on_app_quit(|screen, _| {
            screen.let_go();
            async {}
        })
        .detach();
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        let opening = cx.background_spawn(async move { Reader::open(folder)?.watcher() });
        cx.spawn_in(window, async move |screen, cx| {
            let mut waiting = opening.await.map(|watcher| (true, watcher));
            if let Ok((_, watcher)) = &waiting {
                let stopper = watcher.stopper();
                let _the_window_closed =
                    screen.update(cx, |screen, _| screen.watching = Some(stopper));
            }
            loop {
                let (changed, mut watcher) = match waiting {
                    Ok(ready) => ready,
                    Err(error) => {
                        let _the_window_closed =
                            screen.update(cx, |screen, cx| screen.library_lost(&error, cx));
                        return;
                    }
                };
                let on_screen = screen.update_in(cx, |screen, window, cx| {
                    if changed {
                        screen.reload(window, cx);
                    }
                });
                if on_screen.is_err() || watcher.stopper().is_stopped() {
                    return;
                }
                waiting = cx
                    .background_spawn(async move {
                        watcher.wait(WAIT_LIMIT).map(|changed| (changed, watcher))
                    })
                    .await;
            }
        })
        .detach();
    }

    fn let_go(&mut self) {
        self.reader = None;
        if let Some(stopper) = self.watching.take() {
            stopper.stop();
        }
    }

    fn library_lost(&mut self, error: &Error, cx: &mut Context<Self>) {
        self.let_go();
        self.lost = Some(format!("{error}. {}", error.next_step()));
        cx.notify();
    }

    fn try_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lost = None;
        self.follow(window, cx);
    }

    fn reload(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.let_go();
    }
}
```

`follow` reads once as soon as it starts, and again on each change.

If another program deletes `rookery.db-wal`, `wait` answers `LostJournal` about a second later, even if nobody writes, and saves the changes made before. A write can answer it first. Both call `library_lost`, and the way back is always the same:

1. Stop the wait with the `Stopper`, and drop the `Library`, every `Reader`, and the `Watcher`. The library doesn't open again while one of them is still open, in any program.
2. Show the error with its `next_step`, and don't write while it's on screen.
3. When the person asks, open the library again and read everything from the start, as `try_again` does. Nothing in memory from before is worth keeping.

A waiting `Watcher` only ends at its time limit, unless a `Stopper` ends it. That's why `let_go` also runs when the window closes and when the app quits.

Call `follow` only when the library already exists. Before that, `Reader::open` fails, and the screen shows the error.

Several changes in a row wake the screen only once. What the app itself writes also wakes it. In screen tests, do not start the `Watcher`: everything there runs on a single thread, and its wait freezes the test. Change the library from outside and trigger the read some other way, such as typing in the search. The `testing.md` guide has this test. The code below does not use the `Watcher`.

# Three conversions

- **From `ItemEntry` to `Tile`:** the dimensions come as `u16`, and the color as `[u8; 3]`. An item without an image has zero size, and the mosaic needs some size: the example uses a gray square.
- **From item to caption:** `ItemEntry` does not carry the name, to stay small. `find_with_names` reads the list and the names together, and both follow the same order. The mosaic asks for the name on the thread that draws, so the name has to be in memory already. Do not read one `ItemDetails` per item: with 100,000 items, they take 70 MB and several seconds, against 5 MB for the names.
- **From `Sequence` to identifier:** the functions that change the library ask for the `ItemId`. The example only asks for it at write time, on the other thread. While the library is open, the `Sequence` of an item does not change and does not move to another item. To save a reference in a file or in another app, use the `ItemId`.
- **From `Drawing` to screen:** GPUI asks for pixels in blue, green, and red, and the image comes in red, green, and blue. Without the swap, the colors come out wrong and no error appears. `Frame` comes from the `image` crate, which has to be in `Cargo.toml`: `image = { version = "0.25", default-features = false }`.

# The code

The file is `rookery/examples/album.rs`. The tests add, search, move to Trash, and put back. The `testing.md` guide shows how.

```no_run
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    KeyBinding, Menu, MenuItem, ParentElement, QuitMode, Render, RenderImage, Styled, Task,
    TitlebarOptions, Window, WindowOptions, actions, div, point, px,
};
use image::Frame;
use rookery::store::{Author, Error, ItemEntry, ItemId, Library, Names, Query, Reader, Sequence};
use rookery::tokens::{Brand, Color, ColorMode, neutral};
use rookery::ui::{
    Appearance, Button, Captions, EmptyState, Icon, IconButton, Mosaic, MosaicEvent, NavItem,
    Notice, Notices, Plate, Preview, SearchBox, Searched, Selection, Stage, State, ThemeExt, Tile,
    TileSource, WindowFrame, actions, follow_system, init, set_appearance, set_color_mode,
};
use rookery::{preview, search};

const PREVIEW_SIZE: u32 = 2048;
const WINDOW_BUTTONS: (f32, f32) = (16.0, 15.0);

actions!(album, [Quit]);

struct PhotoList {
    photos: Vec<ItemEntry>,
    names: Names,
    added: usize,
    reader: Mutex<Reader>,
}

impl PhotoList {
    fn search(folder: &Path, typed: &str) -> Result<Self, Error> {
        let reader = Reader::open(folder)?;
        let query = search::parse(typed, &reader.folders()?)?.with_words();
        let (photos, names) = reader.find_with_names(&query)?;
        Ok(Self {
            photos,
            names,
            added: reader.count(&Query::default())?,
            reader: Mutex::new(reader),
        })
    }

    fn sequences(&self, selection: &Selection) -> Vec<Sequence> {
        let selected = selection.indices();
        selected.map(|index| self.photos[index].sequence).collect()
    }

    fn selection_of(&self, sequences: &[Sequence]) -> Selection {
        let sequences: HashSet<&Sequence> = sequences.iter().collect();
        let mut selection = Selection::none();
        for (index, photo) in self.photos.iter().enumerate() {
            if sequences.contains(&photo.sequence) {
                selection.add_range(index..index + 1);
            }
        }
        selection
    }
}

impl TileSource for PhotoList {
    fn total(&self) -> usize {
        self.photos.len()
    }

    fn tile(&self, index: usize) -> Tile {
        let entry = &self.photos[index];
        if entry.width == 0 || entry.height == 0 {
            return Tile {
                width: 1.0,
                height: 1.0,
                color: neutral::N300,
            };
        }
        let [red, green, blue] = entry.color;
        Tile {
            width: f32::from(entry.width),
            height: f32::from(entry.height),
            color: Color::hex(u32::from_be_bytes([0, red, green, blue])),
        }
    }

    fn thumbnail(&self, index: usize) -> Option<Vec<u8>> {
        let sequence = self.photos.get(index)?.sequence;
        self.reader.lock().ok()?.thumbnail(sequence).ok()?
    }

    fn name(&self, index: usize) -> String {
        self.names.name(index).to_owned()
    }

    fn format(&self, index: usize) -> String {
        self.names.format(index).to_owned()
    }
}

fn item_ids(library: &Library, sequences: &[Sequence]) -> Result<Vec<ItemId>, Error> {
    let reader = library.reader()?;
    let items = sequences.iter().map(|sequence| reader.item_id(*sequence));
    items.collect()
}

fn add_folder(folder: &Path, photos: &Path) -> Result<(), Error> {
    let is_new = matches!(Reader::open(folder), Err(Error::LibraryNotFound { .. }));
    let mut library = Library::open_or_create(folder, Author::screen("album"))?;
    if !is_new {
        return Ok(());
    }
    for photo in fs::read_dir(photos).into_iter().flatten().flatten() {
        if photo.path().is_file() {
            library.add(&photo.path())?;
        }
    }
    Ok(())
}

fn enlarge(folder: &Path, sequence: Sequence) -> Option<Arc<RenderImage>> {
    let reader = Reader::open(folder).ok()?;
    let original = reader.original_path(reader.item_id(sequence).ok()?).ok()?;
    let drawing = preview::open(&original, PREVIEW_SIZE).ok()?;
    let mut pixels = drawing.image.into_rgba8();
    for [red, _, blue, _] in pixels.as_chunks_mut::<4>().0 {
        std::mem::swap(red, blue);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

struct Screen {
    folder: Arc<Path>,
    typed: String,
    list: Option<Arc<PhotoList>>,
    failure: Option<Error>,
    focus: FocusHandle,
    search_box: Entity<SearchBox>,
    mosaic: Entity<Mosaic>,
    preview: Entity<Preview>,
    notices: Entity<Notices>,
    read_task: Task<()>,
    write_task: Task<()>,
    enlarge_task: Task<()>,
}

impl Screen {
    fn new(folder: PathBuf, photos: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_box = cx.new(|cx| SearchBox::new("Search your photos", cx));
        cx.subscribe_in(
            &search_box,
            window,
            |screen, _, searched: &Searched, window, cx| {
                screen.search(searched.text.to_string(), window, cx);
            },
        )
        .detach();
        let mosaic = cx.new(|cx| {
            let mut mosaic = Mosaic::new(Arc::new(NoneYet), cx);
            mosaic.show_captions(Captions::Visible, cx);
            mosaic.show_waiting("Opening the library", cx);
            mosaic
        });
        cx.subscribe_in(
            &mosaic,
            window,
            |screen, _, event, window, cx| match event {
                MosaicEvent::Opened(index) | MosaicEvent::PreviewRequested(index) => {
                    screen.open_photo(*index, window, cx);
                }
                MosaicEvent::SelectionChanged => cx.notify(),
                MosaicEvent::MenuRequested(_) => {}
            },
        )
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.on_focus_lost(window, |screen, window, cx| screen.focus.focus(window, cx))
            .detach();
        let mut screen = Self {
            folder: folder.into(),
            typed: String::new(),
            list: None,
            failure: None,
            focus,
            search_box,
            mosaic,
            preview: cx.new(Preview::new),
            notices: cx.new(Notices::new),
            read_task: Task::ready(()),
            write_task: Task::ready(()),
            enlarge_task: Task::ready(()),
        };
        screen.add(photos, window, cx);
        screen
    }

    fn add(&mut self, photos: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder.clone();
        self.load(window, cx, move || {
            add_folder(&folder, &photos)?;
            PhotoList::search(&folder, "")
        });
    }

    fn search(&mut self, typed: String, window: &mut Window, cx: &mut Context<Self>) {
        self.typed = typed;
        if self.list.is_some() {
            self.reload(window, cx);
        }
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (folder, typed) = (self.folder.clone(), self.typed.clone());
        self.load(window, cx, move || PhotoList::search(&folder, &typed));
    }

    fn write(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Library) -> Result<(), Error> + Send + 'static,
        after: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let previous = std::mem::replace(&mut self.write_task, Task::ready(()));
        let folder = self.folder.clone();
        self.write_task = cx.spawn_in(window, async move |screen, cx| {
            previous.await;
            let writing = cx.background_spawn(async move {
                work(&mut Library::open(&*folder, Author::screen("album"))?)
            });
            let written = writing.await;
            let _window_closed = screen.update_in(cx, |screen, window, cx| {
                match written {
                    Ok(()) => after(screen, window, cx),
                    Err(error) => screen.show_notice(Notice::error(error.to_string()), window, cx),
                }
                screen.reload(window, cx);
            });
        });
    }

    fn show_notice(&mut self, notice: Notice, window: &mut Window, cx: &mut Context<Self>) {
        self.notices
            .update(cx, |notices, cx| notices.show(notice, window, cx));
    }

    fn selected(&self, cx: &App) -> Vec<Sequence> {
        let selection = self.mosaic.read(cx).selection();
        self.list
            .as_ref()
            .map_or_else(Vec::new, |list| list.sequences(selection))
    }

    fn move_to_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let photos = self.selected(cx);
        let sent = photos.clone();
        self.write(
            window,
            cx,
            move |library| {
                let items = item_ids(library, &sent)?;
                library.move_to_trash(&items)
            },
            move |screen, window, cx| screen.offer_undo(photos, window, cx),
        );
    }

    fn offer_undo(&mut self, photos: Vec<Sequence>, window: &mut Window, cx: &mut Context<Self>) {
        let message = match photos.len() {
            1 => "1 photo moved to Trash.".to_owned(),
            many => format!("{many} photos moved to Trash."),
        };
        let screen = cx.weak_entity();
        let notice = Notice::new(message).offer("Undo", move |window, cx| {
            let photos = photos.clone();
            let _screen_closed = screen.update(cx, |screen, cx| {
                screen.write(
                    window,
                    cx,
                    move |library| {
                        let items = item_ids(library, &photos)?;
                        library.restore_from_trash(&items)
                    },
                    |_, _, _| {},
                );
            });
        });
        self.show_notice(notice, window, cx);
    }

    fn load(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> Result<PhotoList, Error> + Send + 'static,
    ) {
        let reading = cx.background_spawn(async move { work() });
        self.read_task = cx.spawn_in(window, async move |screen, cx| {
            let loaded = reading.await;
            let _window_closed =
                screen.update_in(cx, |screen, window, cx| screen.show(loaded, window, cx));
        });
    }

    fn show(
        &mut self,
        loaded: Result<PhotoList, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match loaded {
            Ok(list) => {
                let list = Arc::new(list);
                let selected = list.selection_of(&self.selected(cx));
                self.mosaic.update(cx, |mosaic, cx| {
                    mosaic.set_source(list.clone(), window, cx);
                    mosaic.set_selection(selected, cx);
                });
                let is_first = self.list.replace(list).is_none();
                self.failure = None;
                if is_first && !self.typed.is_empty() {
                    self.reload(window, cx);
                }
            }
            Err(error) => self.failure = Some(error),
        }
        cx.notify();
    }

    fn open_photo(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(photo) = self.mosaic.read(cx).photo(index) else {
            return;
        };
        let Some(sequence) = self.list.as_ref().map(|list| list.photos[index].sequence) else {
            return;
        };
        self.preview
            .update(cx, |preview, cx| preview.open(photo, window, cx));
        let folder = self.folder.clone();
        let enlarging = cx.background_spawn(async move { enlarge(&folder, sequence) });
        self.enlarge_task = cx.spawn(async move |screen, cx| {
            if let Some(large) = enlarging.await {
                let _window_closed = screen.update(cx, |screen, cx| {
                    screen
                        .preview
                        .update(cx, |preview, cx| preview.set_image(large, cx));
                });
            }
        });
    }

    fn content(&self) -> AnyElement {
        if let Some(error) = &self.failure {
            return EmptyState::new(Icon::Alert, error.what_happened(), error.next_step())
                .into_any_element();
        }
        match &self.list {
            Some(list) if list.photos.is_empty() => {
                EmptyState::new(Icon::Search, "No photos", "Type another word.").into_any_element()
            }
            _ => self.mosaic.clone().into_any_element(),
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let added = self.list.as_ref().map_or(0, |list| list.added);
        let (label, other_mode) = match cx.theme().mode {
            ColorMode::Light => ("Dark theme", ColorMode::Dark),
            ColorMode::Dark => ("Light theme", ColorMode::Light),
        };
        let trash_button = IconButton::new("trash", Icon::Trash, "Move to Trash");
        let trash_button = if self.mosaic.read(cx).selection().is_empty() {
            trash_button.disabled("Select a photo first.")
        } else {
            trash_button
                .on_click(cx.listener(|screen, _, window, cx| screen.move_to_trash(window, cx)))
        };
        let window_frame = WindowFrame::new(Plate::new("album"), self.content())
            .in_sidebar(
                NavItem::new("all", Icon::Library, "All")
                    .count(added.to_string())
                    .state(State::Active),
            )
            .tool(self.search_box.clone())
            .tool(trash_button)
            .tool(
                Button::new("theme", label)
                    .on_click(move |_, _, cx| set_color_mode(cx, other_mode)),
            );
        div()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_action(cx.listener(|screen, _: &actions::Find, window, cx| {
                screen
                    .search_box
                    .update(cx, |search_box, cx| search_box.focus(window, cx));
            }))
            .child(window_frame)
            .child(self.preview.clone())
            .child(self.notices.clone())
    }
}

struct NoneYet;

impl TileSource for NoneYet {
    fn total(&self) -> usize {
        0
    }

    fn tile(&self, _: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

pub fn root(library: PathBuf, photos: PathBuf, window: &mut Window, cx: &mut App) -> Entity<Stage> {
    let screen = cx.new(|cx| Screen::new(library, photos, window, cx));
    cx.new(|cx| Stage::new(screen, window, cx))
}

fn window_options() -> WindowOptions {
    let (left, top) = WINDOW_BUTTONS;
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("album".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(left), px(top))),
        }),
        ..WindowOptions::default()
    }
}

fn set_up_menu(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([Menu::new("album").items([MenuItem::action("Quit album", Quit)])]);
}

pub fn open(library: PathBuf, photos: PathBuf, cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
    set_appearance(cx, Appearance::System);
    set_up_menu(cx);
    let opening = cx.open_window(window_options(), |window, cx| {
        follow_system(window, cx);
        root(library, photos, window, cx)
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok(_) => cx.activate(true),
            Err(error) => {
                eprintln!("{error}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(library), Some(photos)) = (paths.next(), paths.next()) else {
        return eprintln!("usage: album LIBRARY PHOTOS");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(library, photos, cx));
}
```
