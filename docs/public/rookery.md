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

# Start an app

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

```no_run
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
