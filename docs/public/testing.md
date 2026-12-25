How to test an app without opening a window: press the keys, read what is on screen, and take a picture.

Code that compiles can still be wrong on screen. Write a test for each thing the person does and look at a picture of each screen, in light and dark.

```toml
[dev-dependencies]
gpui = { version = "=0.3.0", features = ["test-support"] }
gpui_platform = { version = "=0.3.0", features = ["test-support"] }
image = { version = "0.25", default-features = false, features = ["png"] }
serde_json = "1"
tempfile = "3"
```

# Press keys and read the screen

Every Rookery component has a role and a name for the screen reader. A test finds components the same way, by name, not by position. Five things to take care of, none of which raises an error when missing:

- **Active window:** without `activate_window`, Tab does not move.
- **Screen reader:** without `simulate_accessibility_activation`, `debug_a11y_tree_json` returns nothing.
- **Releasing the key:** Return only presses a button when the key goes up. `simulate_keystrokes` only presses it down, so send the `KeyUpEvent` too.
- **Time:** the test window does not draw on its own. `advance_clock` moves the clock, and `refresh` asks for the next frame.
- **Disk:** `allow_parking` lets the test wait for work on other threads.

The role comes in English:

| Component | Role |
| :- | :- |
| `Button`, `IconButton`, `NavItem` | `Button` |
| `TextField`, `TextArea`, `NumberField` | `TextInput`, `MultilineTextInput`, `NumberInput` |
| `SearchBox` | `SearchInput`, named "Search" |
| `SegmentedControl` | `RadioGroup`, with one `RadioButton` per option |
| `Switch`, `Checkbox` | `Switch`, `CheckBox` |
| `Slider` | `Slider` |
| `Mosaic` | `ListBox`, named "Items", and one `ListBoxOption` per visible item |
| `PopupMenu` | `PopupMenu`, with one `MenuItem` per entry |
| `Dialog`, `Preview` | `Dialog`. The delete dialog is `AlertDialog` |
| `Notice` | `Status`. An error notice is `Alert` |
| `ImageViewer` | `Image` |
| `Plate` | `Banner` |
| `WindowFrame` | `Navigation` for the sidebar, `Toolbar` for the tools, `Main` for the panel, `Complementary` for the inspector |

Loose text, such as the text of an `EmptyState`, is a `Label`, and what is written comes in `value`, not in `label`.

The tree does not come in screen order. `position_in_set` gives the position of an item in the mosaic, or of an option in a `SegmentedControl` or in `Tabs`, starting at 1. In the example, `names` uses this number to sort them.

A mouse click on the `Plate` crashes the test, because GPUI does not imitate dragging the window. The test window is also always light, and a test cannot change the macOS appearance. Test the launch and the person's choice with `set_appearance` or `set_color_mode`, and check the macOS switch with the app open.

This is `rookery/tests/screen.rs`, which tests the app of the `example.md` guide:

```rust,ignore
#[path = "../examples/album.rs"]
#[expect(
    dead_code,
    reason = "the test opens the window without going through main"
)]
mod album;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{KeyUpEvent, Keystroke, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage};
use rookery::store::{Author, Library, Query, Rating, Reader};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_TAB_STOPS: usize = 40;

struct Harness {
    cx: VisualTestContext,
}

impl Harness {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.run_until_parked();
        let mut cx = VisualTestContext::from_window(cx.windows()[0], cx);
        cx.update(|window, _| window.activate_window());
        cx.simulate_accessibility_activation();
        Self { cx }
    }

    fn tree(&mut self) -> Value {
        self.cx.run_until_parked();
        let json = self
            .cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("the screen reader is on");
        serde_json::from_str(&json).expect("GPUI writes JSON")
    }

    fn names(&mut self, role: &str) -> Vec<String> {
        let tree = self.tree();
        let nodes = tree["nodes"].as_object().into_iter();
        let mut matches: Vec<&Value> = nodes
            .flat_map(|nodes| nodes.values())
            .map(|node| &node["aria"])
            .filter(|aria| aria["role"] == role)
            .collect();
        matches.sort_by_key(|aria| aria["position_in_set"].as_u64());
        matches
            .into_iter()
            .filter_map(|aria| aria["label"].as_str().map(str::to_owned))
            .collect()
    }

    fn focused_name(&mut self) -> Option<String> {
        let tree = self.tree();
        let focus = tree["gpui_focus"].as_str()?;
        let name = tree["nodes"][focus]["aria"]["label"].as_str()?;
        Some(name.to_owned())
    }

    fn tab_to(&mut self, name: &str) {
        let mut stops = 0;
        while self.focused_name().as_deref() != Some(name) {
            stops += 1;
            assert!(stops < MAX_TAB_STOPS, "Tab did not reach {name}");
            self.press_key("tab");
        }
    }

    fn press_key(&mut self, key: &'static str) {
        self.cx.simulate_keystrokes(key);
        self.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(key).expect("the key exists"),
        });
    }

    fn wait_for(&mut self, what: &str, is_ready: impl Fn(&mut Self) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while !is_ready(self) {
            assert!(Instant::now() < deadline, "took too long: {what}");
            std::thread::sleep(Duration::from_millis(5));
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.cx.update(|window, _| window.refresh());
        }
    }

    fn wait_for_photos(&mut self, count: usize) {
        self.wait_for("the photos", |harness| {
            harness.names("ListBoxOption").len() == count
        });
    }
}

fn album_with_two_photos(cx: &mut TestAppContext, folder: &Path) -> (Harness, PathBuf) {
    let (library, photos) = (folder.join("library"), folder.join("photos"));
    std::fs::create_dir(&photos).expect("the temporary folder is writable");
    for (name, color) in [("jay", [58, 95, 138]), ("kiskadee", [176, 138, 60])] {
        RgbImage::from_pixel(64, 48, Rgb(color))
            .save(photos.join(format!("{name}.png")))
            .expect("the temporary folder is writable");
    }
    cx.executor().allow_parking();
    cx.update(|cx| album::open(library.clone(), photos, cx));
    let mut harness = Harness::new(cx);
    harness.wait_for_photos(2);
    (harness, library)
}

fn rate_from_outside(library: &Path) {
    let reader = Reader::open(library).expect("the album created the library");
    let items = reader
        .item_ids(&Query::default())
        .expect("the library opens");
    Library::open(library, Author::screen("album"))
        .and_then(|mut library| library.set_rating(&items, Rating::MAX))
        .expect("the rating is saved");
}

#[gpui::test]
fn search_leaves_only_what_matches(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (mut harness, _) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Search");
    harness.cx.simulate_input("jay");
    harness.wait_for_photos(1);
}

#[gpui::test]
fn undo_restores_from_trash_even_with_another_change_in_between(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (mut harness, library) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Items");
    harness.press_key("home");
    harness.tab_to("Move to Trash");
    harness.press_key("enter");
    harness.wait_for_photos(1);
    rate_from_outside(&library);
    harness.tab_to("Undo");
    harness.press_key("enter");
    harness.wait_for_photos(2);
}

#[gpui::test]
fn search_shortcut_works_after_moving_to_trash(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (mut harness, _) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Items");
    harness.press_key("home");
    harness.tab_to("Move to Trash");
    harness.press_key("enter");
    harness.wait_for_photos(1);
    harness.press_key("cmd-f");
    assert_eq!(harness.focused_name().as_deref(), Some("Search"));
}

#[gpui::test]
fn selection_survives_when_the_list_is_read_again(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (mut harness, _) = album_with_two_photos(cx, folder.path());
    harness.tab_to("Search");
    harness.cx.simulate_input("jay");
    harness.wait_for_photos(1);
    harness.tab_to("Items");
    harness.press_key("home");
    harness.tab_to("Search");
    harness.press_key("cmd-a");
    harness.press_key("backspace");
    harness.wait_for_photos(2);
    harness.tab_to("Move to Trash");
    harness.press_key("enter");
    harness.wait_for_photos(1);
    assert_eq!(harness.names("ListBoxOption"), ["kiskadee.png"]);
}

#[gpui::test]
fn screen_shows_what_another_program_wrote(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (mut harness, library) = album_with_two_photos(cx, folder.path());
    let items = Reader::open(&library)
        .and_then(|reader| reader.item_ids(&Query::default()))
        .expect("the library opens");
    Library::open(&library, Author::terminal("other"))
        .and_then(|mut other| other.move_to_trash(&items[..1]))
        .expect("the other program writes");
    harness.tab_to("Search");
    harness.cx.simulate_input("png");
    harness.wait_for_photos(1);
}
```

# Click a photo

A mosaic item is not a button: to click it, ask the mosaic where the photo is. `Mosaic::photo` only answers for the photos on screen. This is `rookery/tests/right_click.rs`:

```rust,ignore
use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div,
};
use rookery::tokens::{Brand, ColorMode, neutral};
use rookery::ui::{Mosaic, MosaicEvent, Tile, TileSource, init};

struct PhotoTiles;

impl TileSource for PhotoTiles {
    fn total(&self) -> usize {
        3
    }

    fn tile(&self, _: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

struct Screen {
    mosaic: Entity<Mosaic>,
    menu_selection: Vec<usize>,
}

impl Screen {
    fn new(cx: &mut Context<Self>) -> Self {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(PhotoTiles), cx));
        cx.subscribe(&mosaic, |screen, mosaic, event, cx| {
            if let MosaicEvent::MenuRequested(_) = event {
                screen.menu_selection = mosaic.read(cx).selection().indices().collect();
            }
        })
        .detach();
        Self {
            mosaic,
            menu_selection: Vec::new(),
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.mosaic.clone())
    }
}

fn click(
    screen: &Entity<Screen>,
    button: MouseButton,
    modifiers: Modifiers,
    photo: usize,
    cx: &mut VisualTestContext,
) {
    let photo = cx.update(|_, cx| screen.read(cx).mosaic.read(cx).photo(photo));
    let center = photo.expect("the photo is on screen").origin().center();
    cx.simulate_mouse_down(center, button, modifiers);
    cx.simulate_mouse_up(center, button, modifiers);
    cx.run_until_parked();
}

#[gpui::test]
fn menu_applies_to_the_photo_under_the_mouse_or_to_all_selected_ones(cx: &mut TestAppContext) {
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))
        .expect("the fonts come with the package");
    let (screen, cx) = cx.add_window_view(|_, cx| Screen::new(cx));
    cx.run_until_parked();
    let plain = Modifiers::default();
    click(&screen, MouseButton::Left, plain, 0, cx);
    click(&screen, MouseButton::Left, Modifiers::command(), 1, cx);
    for (photo, menu_selection) in [(1, vec![0, 1]), (2, vec![2])] {
        click(&screen, MouseButton::Right, plain, photo, cx);
        assert_eq!(
            cx.update(|_, cx| screen.read(cx).menu_selection.clone()),
            menu_selection
        );
    }
}
```

# Take a picture

The picture comes from the Mac's graphics card, without a window, with the real letters and colors. It does not show the three window buttons, which belong to macOS.

This is `rookery/examples/photo.rs`:

```rust,ignore
#[path = "album.rs"]
#[expect(dead_code, reason = "the photo does not go through the album window")]
mod album;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyWindowHandle, HeadlessAppContext, px, size};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{Motion, init, set_color_mode, set_motion};

const ROUNDS: usize = 60;
const PAUSE: Duration = Duration::from_millis(5);
const STEP: Duration = Duration::from_millis(100);

fn settle(window: AnyWindowHandle, cx: &mut HeadlessAppContext) -> Result<(), Box<dyn Error>> {
    for _ in 0..ROUNDS {
        cx.run_until_parked();
        std::thread::sleep(PAUSE);
        cx.advance_clock(STEP);
        cx.update_window(window, |_, window, _| window.refresh())?;
    }
    cx.run_until_parked();
    Ok(())
}

fn capture(library: PathBuf, photos: PathBuf, output: &str) -> Result<(), Box<dyn Error>> {
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))?;
    cx.update(|cx| set_motion(cx, Motion::Reduced));
    let window = cx
        .open_window(size(px(1200.0), px(760.0)), |window, cx| {
            album::root(library, photos, window, cx)
        })?
        .into();
    for (mode, name) in [(ColorMode::Light, "light"), (ColorMode::Dark, "dark")] {
        cx.update(|cx| set_color_mode(cx, mode));
        settle(window, &mut cx)?;
        cx.capture_screenshot(window)?
            .save(format!("{output}-{name}.png"))?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let [library, photos, output] = paths.as_slice() else {
        return Err("usage: photo LIBRARY PHOTOS OUTPUT".into());
    };
    capture(library.into(), photos.into(), output)
}
```

```bash
cargo run -p rookery --example photo -- LIBRARY_FOLDER PHOTO_FOLDER OUTPUT
```

`Motion::Reduced` makes each change appear at once, so the picture does not catch anything halfway. Call `set_motion` after `init`.

The picture needs the program's main thread. That is why it is an example with `main`, not a `#[test]`.
