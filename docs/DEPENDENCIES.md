# Dependencies

Everything Rookery uses from outside, what it solves, and why it is not worth writing ourselves. `cargo xtask docs` refuses a dependency that is not here.

| Package | What it solves | Why not write it ourselves |
| :- | :- | :- |
| `gpui`, `gpui_platform` | Draws the interface on the GPU, in Rust | It is the engine of a whole editor. It is pinned to an exact version, because it still changes a lot |
| `rusqlite` | The library database, with text search and undo | SQLite is the most tested database there is. It is bundled, to be the same on every Mac |
| `image` | Opens and scales down JPEG, PNG, WebP, and GIF | Reading broken image files is a source of security flaws |
| `moxcms` | Converts to sRGB a photo that comes in another color profile, such as the iPhone's Display P3 | It already came with `image`, which reads the profile from the file and does not apply it. There are many kinds of profile, and reading a broken file is a source of flaws. Only in the `rookery-preview` package |
| `gif` | Writes the animated motions of the documentation, saving only what changed in each frame | It already came with `image`, which does not let you choose this. Only in the image writer of `gallery` |
| `blake3` | The fingerprint of each file | Cryptography is not something to write yourself |
| `rustix` | Free disk space, durable writes, atomic swap of files and apps, and memory that goes back whole to macOS | Avoids `unsafe` in our code |
| `notify` | Says what changed in a folder, as soon as macOS knows | The macOS service can only be called with `unsafe`. Looking at the folder from time to time takes 4% of a core, all the time, with 5,000 files. Only in the `rookery-files` package |
| `uuid` | Identifiers that never repeat, in creation order | Small and standard |
| `unicode-normalization` | Removes accents for search | The Unicode tables change every year |
| `serde`, `serde_json` | Saved searches, reports, and CLI responses in JSON | Standard in Rust |
| `ureq` | Downloads the new version over HTTPS | HTTPS has too many cases |
| `rustls` | The fake server of the update tests | Only in tests |
| `minisign-verify` | Checks the signature of a new version | Cryptography is not something to write yourself. It brings nothing with it |
| `minisign` | Generates the key and signs a version | Only in the publishing tool and in tests |
| `zip` | Opens the package of the new version | Refuses paths and links made to deceive |
| `semver` | Says which version is higher | A public rule, with details that are easy to get wrong |
| `jiff` | The day on the person's clock, for "Later" | Time zones and daylight saving time |
| `candle-core`, `candle-nn` | Run the model of the search by meaning on the Mac's GPU | They are the math base for neural networks in Rust. They only go into the `rookery-indexer` program, never into the app |
| `objc2` | Releases GPU memory after each reading, and says whether the code is on the main thread, which the calls about the appearance need | Talks to macOS with no `unsafe` of ours. Only in the `rookery-indexer` program and in `rookery-ui` |
| `objc2-app-kit` | Reads the macOS "Reduce motion" and "Increase contrast" settings, whether macOS is dark, and an image copied together with text | These are the only functions the system offers for this, and the package already came with `gpui`. The calls are safe: no `unsafe` of ours |
| `objc2-quick-look-thumbnailing`, `objc2-pdf-kit` | The preview of HEIC, video, and PDF, and the text of the PDF | The decoders are already in macOS and are updated with it. Only in the `rookery-macos` package |
| `objc2-image-io` | A HEIC, TIFF, PSD, AVIF, BMP, or RAW photo at its full size | The preview service of macOS only gives a reduced copy. The decoders are already in macOS and are updated with it, and no package in Rust alone opens HEIC. Only in the `rookery-macos` package |
| `objc2-metal`, `objc2-core-video` | Draws a 3D model on the graphics card, as a frame for the window | It is the only door to the graphics card on macOS, and `gpui` already brings both. Only in the `rookery-macos` package |
| `objc2-av-foundation`, `objc2-core-media`, `objc2-core-video` | Playing a video or a sound, and its frames for the window | The decoders are already in macOS, use the GPU, and are updated with it. `gpui` already brings `objc2-core-video`. Only in the `rookery-macos` package |
| `block2`, `objc2-foundation`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-uniform-type-identifiers` | The types that the calls above ask for | They come along with them. Only in the `rookery-macos` package, except `objc2-foundation`, which `rookery-ui` uses to read the clipboard and for the names of the appearances |
| `imagesize` | The dimensions of a HEIC, AVIF, or TIFF photo without opening the image | There are many formats, and it brings nothing with it |
| `base64` | The texture written inside a glTF file | It already came with other packages |
| `sha2` | Checks that the model files are the published ones | The model is published with this checksum. Cryptography is not something to write yourself |
| `tempfile` | Folders that disappear on their own | In tests |
