Measures an app in its own window: how long each frame took, how many thumbnails were ready when they appeared, and how much memory is in use.

A test without a window doesn't show whether scrolling is smooth: only a real window waits for the screen. The measurement opens the app, goes through the steps you wrote, says the numbers, and closes the window.

It's a separate package, in the development dependencies, so nothing of it goes into the app that people download:

```toml
[dev-dependencies]
rookery-measure = { git = "https://github.com/PHMFG/rookery", tag = "v0.4.1" }
```

# Write the steps

The steps are an example of the app. This one measures the album of the `example.md` guide, with 100,000 items in the system's temporary folder, created the first time. In your app, use its own `open` in place of `album::open`:

```rust,ignore
#[path = "../../rookery/examples/album.rs"]
#[expect(dead_code, reason = "the measurement opens the window by itself")]
pub mod album;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::App;
use rookery::cli::create_sample;
use rookery::store::Author;
use rookery::ui::ViewMode;
use rookery_measure::{Measurement, Probe};

const SPEEDS: [(&str, f64); 2] = [("steady scroll", 1_500.0), ("fast scroll", 12_000.0)];

pub fn prepare(folder: &Path, items: usize) -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let (library, photos) = (folder.join("library"), folder.join("photos"));
    std::fs::create_dir_all(&photos)?;
    create_sample(&library, Author::screen("album"), items, &|_, _| {})?;
    Ok((library, photos))
}

pub async fn steps(probe: &mut Probe) {
    probe.opening().await;
    probe.memory("open").await;
    for (name, points_per_second) in SPEEDS {
        let duration = Duration::from_secs(4);
        probe.scroll(name, points_per_second, duration).await;
    }
    let Some(mosaic) = probe.mosaic() else {
        return;
    };
    let each = Duration::from_secs(1);
    probe
        .act("changing the view", 4, each, move |_, cx| {
            mosaic.update(cx, |mosaic, cx| {
                let other = match mosaic.view() {
                    ViewMode::Mosaic => ViewMode::List,
                    ViewMode::Grid | ViewMode::List => ViewMode::Mosaic,
                };
                mosaic.set_view(other, cx);
            });
        })
        .await;
    probe.memory("at the end").await;
}

fn main() -> Result<(), Box<dyn Error>> {
    let measurement = Measurement::new("album").time_limit(Duration::from_secs(60));
    let (library, photos) = prepare(&std::env::temp_dir().join("album-measure"), 100_000)?;
    let open = move |cx: &mut App| album::open(library, photos, cx);
    if std::env::args().any(|argument| argument == "--rehearse") {
        measurement.rehearse(open, steps)?;
    } else {
        measurement.run(open, steps)?;
    }
    Ok(())
}
```

- **Start:** create the `Measurement` in the first line of `main`, because the time of opening counts from there. The name becomes the name of the app that opens, with a hyphen in place of whatever isn't a letter or a number.
- **Window:** the app opens it as it always does. The steps begin with the first frame of the first window with a `Stage` at its root.
- **Opening:** `opening` waits for the thumbnails on screen and says how long they took. To wait again later, without saying a time, use `thumbnails`.
- **Scrolling:** `scroll` moves the newest `Mosaic` at a steady speed, in points per second, and goes back to the top when it reaches the end.
- **Any action:** `act` does the action as many times as you ask, with the time between one and the next, and measures all the frames of that stretch. To press a key, call `window.dispatch_keystroke`.
- **Between the measured parts:** `update` changes something without measuring, `rest` waits, and `mosaic` gives the `Mosaic` that is being measured.
- **Memory:** `memory` says how much is in use now, the peak since the app opened, and what takes up the most, as the `footprint` command of macOS counts.

# Rehearse, then measure

First go through the steps without a window. It shows whether the script reaches the end, without taking over the screen. The times in it aren't real:

```bash
cargo run --release --example measure -- --rehearse
```

Everything in a rehearsal runs on a single thread, so a wait that blocks it, such as the one of the `Watcher`, freezes the app until the time runs out. Give `open` a way to leave the `Watcher` out, as in the tests of the screen.

`rehearse` needs the program's main thread, so it doesn't work inside a `#[test]`. A test with `harness = false` in `Cargo.toml` can call it.

Then measure, and leave the window in front until it closes:

```bash
cargo run --release --example measure
```

macOS only treats a program as an app when it comes in an `.app`. That's why `run` puts a copy of the program in one, in the temporary folder, and opens it again from there, with the same arguments. Give whole paths in the arguments, because the folder where the app opens is another one.

`rehearse` brings along the test part of GPUI, which the app people download doesn't have. To measure without it, turn off the features of `rookery-measure` with `default-features = false`.

# Read the numbers

The report has this format. The numbers here are only an example:

```text
window on screen          212 ms
thumbnails on screen      301 ms
open: 118.4 MB, peak 131.0 MB, 62 thumbnails open
steady scroll: 480 frames, median 8.3 ms, 95% within 8.6 ms, 99% within 9.1 ms, worst 16.7 ms
steady scroll: 100.0% of the images were ready when they appeared
finished in 21 s
```

- **Frames:** on a 120 Hz screen, a new frame comes every 8.3 ms, and at 60 Hz, every 16.7 ms. The median says what is usual. The 99% and the worst say whether it stutters.
- **Images ready:** an item without an image, which shows an icon or only its color, counts as ready as soon as the mosaic knows that it has none.
- **`NOT VALID`:** the part has to be measured again. It appears when the window lost the focus, because GPUI then draws at most 30 frames per second, and when no frame was drawn.
- **End:** the last line is `finished in`. Without it, `run` returns `Failure::Unfinished`: someone closed the window, or the steps ran past the time limit. The limit is 2 minutes, and `time_limit` changes it. When it runs out, the window closes by itself.
