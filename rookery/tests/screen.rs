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
