Opens almost any file as an image: photos, video, 3D models, PDF, and fonts.

```no_run
use rookery_preview::{Failure, open};

match open("chair.glb".as_ref(), 1024) {
    Ok(drawing) => println!("{} × {}", drawing.width, drawing.height),
    Err(Failure::NoPreview) => println!("this kind has no image"),
    Err(Failure::Damaged(cause)) => println!("{cause}"),
}
```

| File | Who draws it |
| :- | :- |
| JPEG, PNG, WebP, GIF | Rookery, at the original size |
| GLB, glTF | Rookery: the model with its texture, seen from the side and from above, with a transparent background |
| HEIC, AVIF, TIFF, PSD, RAW, JPEG XL, BMP | macOS, up to the original size |
| SVG, ICO, ICNS | macOS |
| MP4, MOV, M4V | macOS, with a frame of the video |
| PDF, DOCX, XLSX, PPTX, Pages, Numbers, Keynote, RTF | macOS, with the first page |
| TTF, OTF, OBJ, STL, PLY, USDZ | macOS |

The second argument of `open` is the longest side of the image, for the files that are drawn when you open them. `Drawing` carries the image and the true dimensions of the photo or video, which can be larger.

To see a photo with all its pixels, ask for `u32::MAX`. The photo comes out at its own size, never larger. The other files come out at 4,096 pixels at most. When macOS refuses to draw one that large, it comes out at 2,048, or at 1,024 if that is refused too: a square SVG comes out at 2,048 on macOS 27, and at 1,024 on macOS 26.

Up to 2,048 pixels, a photo that macOS opens is read in a system process, so a broken file does not take the app down with it. Above that, macOS reads it inside the app. Ask for a large side only for the photo the person opened, and keep thumbnails small.

A whole photo that macOS opens takes 4 bytes per pixel, and twice that while it opens. Measured on an M5 Pro, a HEIC of 48 megapixels opens in 0.25 seconds, uses 410 MB at the peak, and 195 MB after that. Open one at a time. A photo that would take more than 512 MB, about 134 megapixels, returns `Failure::NoPreview`: ask again for 2,048.

`Drawing::image` is always in sRGB. A photo from an iPhone, which comes in Display P3, is converted when opened, and the same goes for Adobe RGB, ROMM RGB, and the gray profiles. A color that sRGB cannot reach becomes the closest one. An image in sRGB or with no profile comes out with the pixels of the file, without conversion. A profile that cannot be read, or that does not match the image, is set aside, and the image opens anyway.

The library already uses this package for thumbnails, and the indexer uses it to read what a file shows. An app calls it to show an item large.

`Drawing::image` is a `DynamicImage`, from the `image` package. The `Preview` component of the interface asks for a `RenderImage`, from GPUI, with red and blue swapped. The `enlarge` function, in the guide `example.md`, does the whole conversion.

# A 3D model

`open` already draws a GLB. `Model` is for whoever needs to stop halfway, or to draw the same model more than once:

```no_run
use std::sync::atomic::{AtomicBool, Ordering};

use rookery_preview::Model;

static WANTED: AtomicBool = AtomicBool::new(true);

let model = Model::open("chair.glb".as_ref(), || WANTED.load(Ordering::Relaxed))?;
println!("{} triangles", model.triangle_count());
model.draw(1024)?.save("chair.png").ok();
# Ok::<(), rookery_preview::Failure>(())
```

- **`Model::open` reads the file, and waits for it**, so call it outside the thread of the screen. It asks the function many times along the way. When the answer is no, it stops and returns `Failure::NoPreview`.
- **`draw`** makes the same image as `open`, with 4,096 pixels at most on its longest side.
- **To turn it live**, `mesh` and `stand` go to the `ModelRenderer` of `rookery-macos`. `Model::from_texture` makes a ball with an image as its skin, for looking at a texture on something round. `ModelStand::camera` gives the camera for an angle and a size. At `Angle::START` the frame has the same framing as `draw`, so one can take the place of the other without a jump. At any angle, the whole model fits.
- **`Model::from_texture` checks the file.** If it is not an image, or a part of it is missing, it returns `Failure::NoPreview`.
- Dropping a `Model` gives its memory back to macOS at once. A file with more than 6 million triangles has no preview.

# What has no preview

- WebM, MKV, and AVI, which macOS does not open.
- FBX and 3MF.
- GLB compressed with Draco or meshopt, and glTF with parts in other files.
- A file that takes more than 20 seconds.

These still go into the library and are found by name, tag, and note.

To see a preview: `cargo run --release -p rookery-preview --example draw -- OUTPUT_FOLDER FILES`.
