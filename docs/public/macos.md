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

`MovieFile` and `Movie` play a video or a sound:

```no_run
use std::time::Duration;

use rookery_macos::{Movie, MovieFile, Precision};

let file = MovieFile::open("movie.mov".as_ref(), Duration::from_secs(20))?;
println!("{:?}, {:?}, sound: {}", file.duration(), file.dimensions(), file.has_sound());
let movie = Movie::new(&file, 1920)?;
movie.seek(Duration::from_secs(5), Precision::Exact);
movie.play();
if let Some(frame) = movie.next_frame() {
    println!("the frame of {:?}", frame.shown_at());
}
# Ok::<(), rookery_macos::Failure>(())
```

- **`MovieFile::open` reads what the file has, and waits for it**, so call it outside the thread of the screen. A file that macOS does not play, such as WebM or MKV, a file cut in the middle, and a missing file return `Failure::NotPlayable`. `dimensions` is `None` for a sound, and comes already upright for a video recorded with the phone on its side.
- **`Movie::new` only works on the main thread**, where the window is. It starts paused, at the beginning. `play`, `pause`, and `set_muted` act at once, `is_playing` says whether the time is moving, which it stops doing at the end, and `position` is the time of now. Dropping it stops the sound and gives back the memory. If the file stops being readable halfway, `failure` says why.
- **`next_frame` returns the frame of this moment, and only once.** Between two frames the answer is `None`: keep showing the last one. No side is longer than the number given to `Movie::new`, and `resize` changes it. Ask for the size of the view, because a larger frame only takes more memory.
- **A `VideoFrame` turns into what `gpui::surface` draws**, with `into()`. The color is already converted: a video in HD or HDR shows the colors macOS gives it in sRGB. One limit is known: in old videos in standard definition, pure green and pure cyan come out stronger than macOS shows them.
- **`seek` with `Precision::Nearby`** goes to a place where the video can start quickly, which may be seconds away, and is for while the person drags. `Precision::Exact` lands on the frame of that time, and takes longer.
- A damaged video plays the parts that macOS can read. The others give no frame.

`movie_frames` gets still frames of a video, as a `Bitmap`, for a strip that follows the mouse or for finding its colors:

```no_run
use std::time::Duration;

use rookery_macos::{MovieFile, movie_frames};

let patience = Duration::from_secs(20);
let file = MovieFile::open("movie.mov".as_ref(), patience)?;
let moments = (0..10).map(|tenth| file.duration() * tenth / 10);
for frame in movie_frames(&file, moments, 400, patience).flatten() {
    println!("{:?}: {} x {}", frame.shown_at, frame.bitmap.width, frame.bitmap.height);
}
# Ok::<(), rookery_macos::Failure>(())
```

- **Each `MovieFrame` is the exact frame of its moment**, upright, in sRGB, with no side longer than the one asked for. `shown_at` is when that frame starts. A moment after the picture ends brings the last frame, and one before it starts brings the first, even if the sound is longer.
- **It reads one frame each time the loop asks**, and waits for it, so call it outside the thread of the screen, and stop whenever you want. A frame takes 10 to 100 ms, more in videos with few complete frames.
- A frame that can't be read is a `Failure`, and the next ones still come. In a sound, all of them are.

An app almost never uses this package directly. To open any file as an image, use `rookery-preview`.
