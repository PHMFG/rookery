<img src="docs/brand/cover.png" alt="rookery: Components and assets for apps in Rust" width="100%">

**Rookery is the Rust base of the by ph apps.** It keeps each file only once, finds it later, and brings the interface components. It is written once, and what gets better here gets better in every app.

A rook is a bird in the crow family and also the chess piece. A rookery is the colony where rooks nest together.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/library-dark.svg"><img src="docs/brand/icons/library-light.svg" width="20" height="20" alt=""></picture>&nbsp; What it does

| Part | What it does |
| :- | :- |
| **Keeps** | The original is never changed, a duplicate takes no extra space, and everything you do can be undone |
| **Finds** | By text, by filters, and by meaning. All on your computer |
| **Draws** | The same buttons, windows, and mosaic in every app. Rookery gives the shape, and the app gives the color |
| **Notifies** | What one app writes shows up in the other, with nothing to export |
| **Looks after** | Checks, repairs, backs up, and restores the library with one command |
| **Updates** | The app tells you, downloads, verifies, and switches to the new version with one button |

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/blocks-dark.svg"><img src="docs/brand/icons/blocks-light.svg" width="20" height="20" alt=""></picture>&nbsp; The packages

| Package | What it does |
| :- | :- |
| [`rookery`](docs/public/rookery.md) | Brings them all together in a single dependency, with each part turned on by name |
| [`rookery-tokens`](docs/public/tokens.md) | Colors, radii, spacing, and timing |
| [`rookery-ui`](docs/public/ui.md) | The interface components and the mosaic |
| [`rookery-media`](docs/public/media.md) | Plays videos and turns 3D models in the window |
| [`rookery-store`](docs/public/store.md) | Adds, organizes, undoes, notifies, backs up, and repairs |
| [`rookery-preview`](docs/public/preview.md) | Opens photos, videos, 3D models, PDFs, and fonts as images |
| [`rookery-macos`](docs/public/macos.md) | The only package that calls macOS directly |
| [`rookery-search`](docs/public/search.md) | Understands the search and combines words, filters, and meaning |
| [`rookery-indexer`](docs/public/indexer.md) | The separate program that reads the meaning of images |
| [`rookery-update`](docs/public/update.md) | One-button updating |
| [`rookery-report`](docs/public/report.md) | Crash reports, which stay on your Mac |
| [`rookery-files`](docs/public/files.md) | Safe writes of ordinary files, which other programs also change, with versions, and what changed in a folder |
| [`rookery-cli`](docs/public/cli.md) | The maintenance command line and the base for the others |
| [`rookery-measure`](docs/public/measure.md) | Measures an app in its own window: frames, thumbnails, and memory |
| [`gallery`](docs/public/gallery.md) | A minimal app, to see the components and measure memory |

The interface does not know the data, and the data does not know the interface. The app is what joins the two.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/task-dark.svg"><img src="docs/brand/icons/task-light.svg" width="20" height="20" alt=""></picture>&nbsp; Status

Version 0.4.1 is ready for apps to use. It protects the library when another program, such as a cleaning one, deletes or replaces its files while an app has it open. [From 0.4.0 to 0.4.1](docs/UPGRADING.md) says what works in another way. A library made with 0.1 or 0.2 does not open in it, and nothing in that library is changed: see [From 0.2.0 to 0.3.0](docs/UPGRADING.md#from-020-to-030). The [`rookery`](docs/public/rookery.md) guide shows how to start an app, there is [a complete app](docs/public/example.md) to start from, and [Testing](docs/public/testing.md) teaches you to test without opening a window.

On an M5 Pro, with 100,000 items, the window opens with its thumbnails in less than half a second and everything moves at 120 frames per second. At rest, it uses close to 80 MB. While scrolling, up to 170 MB, and most of that belongs to the graphics card.

What is still missing:

- Previews of WebM, MKV, FBX, and compressed GLB. These files go into the library and are found by name, without an image.
- Updating with an app approved by Apple. Until then, it has been tested with a stand-in server.
- Reading the images takes close to 0.4 seconds per photo, in the background. A library of 100,000 photos takes hours the first time.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/code-dark.svg"><img src="docs/brand/icons/code-light.svg" width="20" height="20" alt=""></picture>&nbsp; Run it on your Mac

You need [Rust](https://rustup.rs) and Xcode. The right version of Rust is downloaded automatically.

```bash
git clone https://github.com/PHMFG/rookery
```

```bash
cd rookery && git config core.hooksPath .githooks && cargo xtask verify
```

To see the components with 100,000 test images:

```bash
cargo run --release -p gallery
```

To create a test library and check that everything is all right with it:

```bash
cargo run --release -p rookery-cli -- sample /tmp/test-library
```

```bash
cargo run --release -p rookery-cli -- check --library /tmp/test-library
```

To measure memory and speed on your Mac:

```bash
cargo xtask measure
```

To build the documentation site, after running `brew install mdbook`:

```bash
cargo xtask site
```

It comes out in `target/site/book/index.html`. [`SKILL.md`](docs/ai/SKILL.md) teaches an AI agent to build an app with Rookery, from the same guides.

The rule book of the interface is in [docs/DESIGN.md](docs/DESIGN.md), and the reason for each outside package is in [docs/DEPENDENCIES.md](docs/DEPENDENCIES.md).

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/color-dark.svg"><img src="docs/brand/icons/color-light.svg" width="20" height="20" alt=""></picture>&nbsp; The brand

The rook exists only in black or in white. The colors are flat, with no gradient, and one color turns into another in square cells.

<img src="docs/brand/palette.png" alt="Black #131313, white #FFFFFF, and gray #EFEFEF" width="432">

Apps made with it carry the badge:

<img src="docs/brand/made-with-rookery.svg" alt="made with rookery" width="217">

## The family

<table><tr><td width="33%"><a href="https://github.com/PHMFG/rookery"><img src="docs/brand/cover.png" alt="rookery"></a><br>The Rust base</td><td width="33%"><a href="https://github.com/PHMFG/magpie"><img src="docs/brand/family/magpie.png" alt="magpie"></a><br>Keeps and finds your references</td><td width="33%"><a href="https://github.com/PHMFG/weaver"><img src="docs/brand/family/weaver.png" alt="weaver"></a><br>Notes you weave your own way</td></tr></table>

## License

You can use the code under the [MIT](LICENSE-MIT) license or the [Apache 2.0](LICENSE-APACHE) license, whichever you choose. What you send here comes in under the same two.

The brand is not covered by the licenses: the name by ph, the names and symbols of the apps, the birds, and the covers remain reserved.

The icons are based on [Pixelarticons](https://pixelarticons.com), by Gerrit Halfmann, MIT license. The typeface is [Sora](https://github.com/sora-xor/sora-font), OFL license. The photos in the examples come from [iNaturalist](https://www.inaturalist.org), CC0 license. The notices and the origin of each photo are in [third-party/](third-party/).
