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

`ModelRenderer` draws a 3D model with the graphics card, as frames for `gpui::surface`. A `ModelMesh` has the corners, the triangles, the parts with their colors, and the files of the textures. The `Model` of `rookery-preview` makes it, and the camera too. A `ModelCamera` says where each point lands, from -1 to 1 across the frame and from 0 to 1 in depth, in rows of four numbers, the `CameraRow`:

```no_run
use rookery_macos::{ModelCamera, ModelMesh, ModelRenderer};

fn first_frame(mesh: &ModelMesh, camera: ModelCamera) -> Result<(), rookery_macos::Failure> {
    let white = [255; 3];
    let mut renderer = ModelRenderer::new(mesh, (640, 480), || true)?;
    let frame = renderer.finished_frame(camera, white)?;
    println!("{:?}", frame.to_bitmap().map(|bitmap| bitmap.width));
    while renderer.is_drawing() {
        renderer.frame(camera, white);
    }
    renderer.resize((800, 600))?;
    Ok(())
}
```

- **`ModelRenderer::prepare` gets the shader ready.** The first time on a Mac it takes about 100 ms, and a few after that. Call it outside the thread of the screen, before the first model.
- **`ModelRenderer::new` checks the whole mesh and opens the textures**, at 1,024 pixels at most, so call it outside the thread of the screen, and then take it there. It asks the function between textures, and stops when the answer is no. A texture that macOS does not read is left out, and the part keeps its color.
- **`frame` never waits.** It asks for a drawing from this camera, and returns the last one that is ready. While `is_drawing` says yes, ask again in the next frame of the window. `finished_frame` waits for the exact one, and is for the first frame and for tests.
- **Show a `ModelFrame` right away, and don't keep it.** The renderer has three, and draws over them in turns: a frame you kept changes its picture a few frames later. To keep one, use `to_bitmap`.
- A part only has holes if it has `hole_below`: what is less opaque than that is not drawn, and the rest is solid. With `None`, the part is whole, whatever its color and its texture say.
- The background is part of the frame, because `gpui::surface` has no transparency: give it the color of the panel.
- `Failure::NotDrawable` has the reason, such as a mesh that points outside itself.

An app almost never uses this package directly. To open any file as an image, use `rookery-preview`.
