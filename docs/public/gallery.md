Shows the Rookery components working together and measures memory and speed.

To read the code of a small app, see the `example.md` guide. The gallery code is larger, because it also measures and draws the pictures of the documentation.

`cargo run --release -p gallery` opens the window. The first time, it creates a test library with 100,000 items in the system's temporary folder.

- **Mosaic:** the whole library, as a mosaic, grid, or list, with adjustable thumbnail size. The search field understands the Rookery language, such as `cat type:image stars:5`.
- **Components:** each interface component, in light and dark.
- **Motions:** the 32 motions of the book, one per card. "Replay" shows a motion again. For the ones that respond to your hand, the card says what to do. `--motions` opens straight into this view.
- **Image:** a zoomable image with two annotations. The Annotate button and a click on the image add one more. `--image` opens straight into this view.
- **Window frame:** the sidebar, the plate, and the inspector arranging themselves to fit the width of the window.

The screen follows what another program writes. With the window open, run this in another terminal:

```bash
cargo run --release -p gallery -- --create-only --folder "$TMPDIR/rookery-gallery/library" --items 100300
```

`cargo xtask measure` opens the gallery in an `.app`, scrolls the screen on its own, switches the theme, reloads the photos, and changes views for about 35 seconds, then shows the numbers. Keep the window in front while it runs: out of focus, GPUI draws at most 30 frames per second. The `measure.md` guide shows how to do the same with your app.

`cargo test -p gallery --test theme -- --check` opens a macOS window that never appears on screen, changes the appearance of the app, and checks that the theme follows.

`cargo test -p gallery --test portraits -- --portraits` draws the components as pictures, without opening a window. In the `strips` folder, each motion becomes a strip of frames, in light and dark. To make only some of them, give part of the name: `STRIP=leap`.

`cargo test --profile fast -p gallery --test portraits -- --time` measures, also without a window, how long the processor takes to build each frame of the larger motions.

`-- --time-viewer`, in the same command, opens two large images, compares the actual size with the original, dot by dot, and measures the time and memory of zooming.

The test app does not use the Documents folder. macOS would see each build as a new app and would ask for permission again.
