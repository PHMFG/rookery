The only package that calls macOS itself with `unsafe`. Everything that needs it stays here, so it is easy to review. The other packages forbid `unsafe`.

```no_run
use std::time::Duration;

use rookery_macos::{draw, paint, pdf_text};

let bitmap = paint("photo.heic".as_ref(), 1024, Duration::from_secs(20))?;
println!("{} × {}", bitmap.width, bitmap.height);
draw(
    "movie.mov".as_ref(),
    "/tmp/preview.png".as_ref(),
    1024,
    Duration::from_secs(20),
)?;
let opening = pdf_text("recipe.pdf".as_ref(), 12_000);
# Ok::<(), rookery_macos::Failure>(())
```

`paint` asks the macOS preview service, the same one Finder uses, for an image of the file. The `Bitmap` carries the pixels in sRGB, row by row, with red, green, blue, and opacity in one byte each. The file is opened by a system process, so a broken file does not take the app down with it. If it runs past the time limit, the request is canceled and the answer is `Failure::TimedOut`.

`draw` makes the same request and writes a PNG. Prefer `paint` when color matters: if the image has a color outside sRGB, macOS darkens the whole PNG by about 4% to fit it.

`pdf_text` returns the beginning of the text in a PDF, or `None` if the PDF only has images.

An app almost never uses this package directly. To open any file as an image, use `rookery-preview`.
