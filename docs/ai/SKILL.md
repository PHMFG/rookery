---
name: rookery
description: Builds Rust apps for macOS with Rookery, the base with window, interface components, mosaic, file library, search, command line, and updates. Use it when the project depends on the `rookery` package, or when asked for an app, a screen, or a CLI made with Rookery.
---

# Build an app with Rookery

Rookery is a Rust library, for macOS only, built on GPUI. Components and functions have English names: `Button`, `TextField`, `on_click`.

This skill is for version 0.4.1 of Rookery. If the app uses another one, follow the guides that come with its dependency.

## How to work

1. Create the files from "Start an app", further down, and run `cargo check`. The first time takes a few minutes.
2. Find the guides folder. The guides come with the dependency, at the same version the app uses:

   ```bash
   cargo metadata --format-version 1 | grep -o '[^"]*/rookery/Cargo.toml' | head -1 | sed 's|rookery/Cargo.toml|docs/public|'
   ```

3. Read all of `example.md`. It is a complete app, with reading and writing off the screen thread, search, mosaic, preview, and Trash. Start from it when the request is similar.
4. Before you use a part, read all of its guide, in the table below.
5. To check a name, a type, or the variants of an `enum`, open the file in `reference/` with the same name as the guide, such as `reference/ui.md`. It is generated from the code and lists the public names with their types. Do not invent function names.
6. Run `cargo check` after each finished part, not only at the end.
7. Test what the person does on screen, and look at a picture of each screen, in light and dark. Compiling does not prove that the screen is right. The `testing.md` guide has the code ready.

Without the downloaded dependency, read the same guides at https://github.com/PHMFG/rookery/tree/v0.4.1/docs/public.

## The guides

| Guide | What is in it |
| :- | :- |
| `example.md` | A whole app in one file: it adds a folder of photos, searches, shows the mosaic, opens the preview, and moves to Trash with a way back. |
| `ui.md` | The interface components and the mosaic. This package doesn't read any database or disk: the app hands it the data. |
| `media.md` | Plays a video in the app's window, and turns a 3D model, with what macOS already has. The app gives the path of the file, and this package reads it off the thread of the screen. |
| `tokens.md` | Colors, radii, spacing, timing, and text styles of the by ph family. |
| `gallery.md` | Shows the Rookery components working together and measures memory and speed. |
| `store.md` | Stores, organizes, searches, backs up, checks, and repairs the files of a library, with undo. |
| `search.md` | Understands what a person types in the search field and combines words, filters, and meaning. |
| `indexer.md` | Search by meaning: "cats" finds the photo of a cat named `IMG_0042.png`. |
| `preview.md` | Opens almost any file as an image: photos, video, 3D models, PDF, and fonts. |
| `cli.md` | What the apps' command line tools have in common, and the `rookery` program, which takes care of the library. |
| `testing.md` | How to test an app without opening a window: press the keys, read what is on screen, and take a picture. |
| `measure.md` | Measures an app in its own window: how long each frame took, how many thumbnails were ready when they appeared, and how much memory is in use. |
| `files.md` | Writes ordinary files, such as text files the person also opens in other programs, without losing what someone else saved, follows what changes in a folder, and keeps versions. |
| `update.md` | Looks for a new version of the app on GitHub, downloads it, checks who signed it, swaps the `.app`, and opens the new version. |
| `report.md` | Records, on the Mac itself, where an app crashed. Nothing is sent. |
| `macos.md` | The only package that calls macOS itself with `unsafe`. Everything that needs it stays here, so it is easy to review. The other packages forbid `unsafe`. |

In the guides, each package appears under its own name. In the app, everything comes through `rookery`: `rookery_ui::Button` becomes `rookery::ui::Button`, and `rookery_store::Library` becomes `rookery::store::Library`.

In the examples, a line that starts with `# ` is part of the code. When you copy it, remove the `# `.

## The `rookery` package

The base of the by ph apps, in a single dependency. Each part is turned on by name.

```toml
[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery", tag = "v0.4.1" }
```

| Part | What it brings |
| :- | :- |
| `store` | The library: adds, organizes, backs up, repairs, and undoes changes |
| `preview` | Any file as an image, to show an item large |
| `media` | Video and 3D models in the window. Brings `ui` along |
| `search` | Search by words, filters, and meaning, with the indexer client. The model lives in a separate program, `rookery-indexer` |
| `ui` | The colors, the interface components, and the mosaic |
| `update` | One-button updating |
| `report` | Crash reports, kept only on the Mac |
| `files` | Safe writes of ordinary files, which other programs also change, with versions, and what changed in a folder |
| `cli` | What command line tools have in common, and the functions that format numbers, sizes, and plurals, which also work on screen. Not turned on by default |

A command line tool does not need the interface. It turns on only what it uses:

```toml
rookery = { git = "https://github.com/PHMFG/rookery", tag = "v0.4.1", default-features = false, features = ["cli", "search"] }
```

### Start an app

An app with a window needs three files. `rust-toolchain.toml` uses the same Rust version as Rookery:

```toml
[toolchain]
channel = "1.100.1"
components = ["rustfmt", "clippy"]
```

`Cargo.toml` brings in Rookery and GPUI, at the exact version Rookery uses. Two versions of GPUI in the same app cannot work together. The release profile also has to be repeated, because Cargo does not inherit the one from a dependency:

```toml
[package]
name = "my-app"
version = "0.1.0"
edition = "2024"

[dependencies]
rookery = { git = "https://github.com/PHMFG/rookery", tag = "v0.4.1" }
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", features = ["font-kit", "runtime_shaders"] }

[profile.release]
lto = "fat"
codegen-units = 1
strip = "debuginfo"
```

And `main.rs` sets up the components, opens the window, and puts the `Stage` at the root:

```rust
use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{
    Appearance, Backdrop, EmptyState, Icon, Stage, follow_system, init, set_appearance,
};

struct Screen;

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Backdrop::new(|theme| theme.background.panel))
            .child(EmptyState::new(
                Icon::Import,
                "Nothing here yet",
                "Drop a file.",
            ))
    }
}

pub fn open(cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
    set_appearance(cx, Appearance::System);
    let opening = cx.open_window(WindowOptions::default(), |window, cx| {
        follow_system(window, cx);
        let screen = cx.new(|_| Screen);
        cx.new(|cx| Stage::new(screen, window, cx))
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
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(open);
}
```

`open_window` returns a `Task`. Until it finishes, the window does not exist yet: dropping the `Task` cancels the request, and the app opens with no window and no error. That is why the example waits for it inside `spawn`, and `detach` lets the wait go on by itself.

`QuitMode::LastWindowClosed` quits the app along with the last window. Without it, the app stays open in the Dock, as is usual on macOS.

This example is in `rookery/examples/start.rs`, and a test checks that the window opens. The next step is the guide `example.md`: a whole app, with a library, search, mosaic, and preview.
