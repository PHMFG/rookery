The only package that calls macOS itself with `unsafe`. Everything that needs it stays here, so it is easy to review. The other packages forbid `unsafe`.

```no_run
use std::time::Duration;

use rookery_macos::{draw, open_photo, paint, pdf_text};

let bitmap = paint("photo.heic".as_ref(), 1024, Duration::from_secs(20))?;
println!("{} × {}", bitmap.width, bitmap.height);
draw(
    "movie.mov".as_ref(),
    "/tmp/preview.png".as_ref(),
    1024,
    Duration::from_secs(20),
)?;
let photo = open_photo("photo.heic".as_ref(), u32::MAX, 512 * 1024 * 1024)?;
println!("{} × {}", photo.width, photo.height);
let opening = pdf_text("recipe.pdf".as_ref(), 12_000);
# Ok::<(), rookery_macos::Failure>(())
```

`paint` asks the macOS preview service, the same one Finder uses, for an image of the file. The `Bitmap` carries the pixels in sRGB, row by row, with red, green, blue, and opacity in one byte each. The file is opened by a system process, so a broken file does not take the app down with it. If it runs past the time limit, the request is canceled and the answer is `Failure::TimedOut`.

`draw` makes the same request and writes a PNG. Prefer `paint` when color matters: if the image has a color outside sRGB, macOS darkens the whole PNG by about 4% to fit it.

`open_photo` opens a HEIC, TIFF, PSD, AVIF, BMP, or RAW photo with all its pixels, which `paint` does not do: above about 2,400 pixels on a side, the preview service gives up. The photo comes upright, in sRGB, and no side is longer than the second argument. `Photo` carries the `Bitmap` and the true dimensions of the photo. A photo that would take more bytes than the third argument is refused before it is read. The file is opened inside the app, and not in a system process, so use it only for a photo the person asked to see large. For thumbnails, use `paint`.

`pdf_text` returns the beginning of the text in a PDF, or `None` if the PDF only has images.

`Block` is a list of numbers, such as the `ModelVertex` of a 3D model, whose memory goes back to macOS as soon as it is dropped. `Block::zeroed` starts it full of zeros, and returns `None` if there is no memory. Use it for tens of megabytes: a `Vec` that large stays counted against the app after it is gone.

An app almost never uses this package directly. To open any file as an image, use `rookery-preview`.
