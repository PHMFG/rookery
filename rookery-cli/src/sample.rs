use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use image::{Rgb, RgbImage};
use rookery_store::{Author, Error, ItemId, Library, PreparedFile, Rating};

const DISTINCT_IMAGES: usize = 3_000;
const SIDE: u32 = 640;
const SHUFFLE_STEP: usize = 1_009;
const BATCH_SIZE: usize = 5_000;
const SUBJECTS: [&str; 10] = [
    "cat", "beach", "street", "poster", "house", "bird", "plate", "fabric", "sky", "letter",
];
const QUALIFIERS: [&str; 7] = [
    "blue",
    "old",
    "in the morning",
    "at night",
    "upright",
    "close up",
    "in the sun",
];

pub fn create_sample(
    folder: &Path,
    author: Author,
    items: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<Library, Error> {
    let mut library = Library::open_or_create(folder, author)?;
    let existing = library.reader()?.total()?;
    if existing >= items {
        return Ok(library);
    }
    let prepared = draw_all(folder, items.min(DISTINCT_IMAGES), progress)?;
    let order: Vec<&PreparedFile> = (existing..items)
        .map(|number| &prepared[number * SHUFFLE_STEP % prepared.len()])
        .collect();
    for batch in order.chunks(BATCH_SIZE) {
        let added_items = library.add_prepared(batch.iter().copied())?;
        let new_items: Vec<ItemId> = added_items.into_iter().map(|added| added.item()).collect();
        organize(&mut library, &new_items)?;
    }
    Ok(library)
}

fn organize(library: &mut Library, items: &[ItemId]) -> Result<(), Error> {
    for (number, part) in items
        .chunks(items.len().div_ceil(SUBJECTS.len()))
        .enumerate()
    {
        let subject = SUBJECTS[number % SUBJECTS.len()];
        library.add_tags(part, &[subject, QUALIFIERS[number % QUALIFIERS.len()]])?;
        let folders = library.reader()?.folders()?;
        let folder = match folders.iter().find(|folder| folder.name == subject) {
            Some(folder) => folder.id,
            None => library.create_folder(subject, None)?,
        };
        library.add_to_folder(&part[..part.len() / 2], folder)?;
        library.set_rating(&part[..part.len() / 5], Rating::MAX)?;
    }
    Ok(())
}

fn draw_all(
    folder: &Path,
    count: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<Vec<PreparedFile>, Error> {
    let scratch_dir = std::env::temp_dir().join(format!("rookery-sample-{}", std::process::id()));
    fs::create_dir_all(&scratch_dir).map_err(error_at(&scratch_dir))?;
    let numbers: Vec<usize> = (0..count).collect();
    let prepared = rookery_store::in_parallel(&numbers, progress, |number| {
        let name = format!(
            "{} {} {number:04}.jpg",
            SUBJECTS[number % SUBJECTS.len()],
            QUALIFIERS[number % QUALIFIERS.len()]
        );
        let path = scratch_dir.join(name);
        draw(*number)
            .save(&path)
            .map_err(|cause| error_at(&path)(std::io::Error::other(cause)))?;
        Library::prepare(folder, &path)
    });
    let cleanup = fs::remove_dir_all(&scratch_dir).map_err(error_at(&scratch_dir));
    let prepared = prepared.into_iter().collect::<Result<_, _>>()?;
    cleanup?;
    Ok(prepared)
}

fn error_at(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.to_path_buf();
    move |cause| Error::File { path, cause }
}

fn draw(number: usize) -> RgbImage {
    let seed = number as f32;
    let ratio = 0.6 + (seed * 0.618_034).fract() * 1.2;
    let height = (SIDE as f32 * ratio) as u32;
    let hue = (seed * 0.754_877).fract() * TAU;
    let waves = 2.0 + (seed * 0.569_84).fract() * 9.0;
    let rotation = (seed * 0.324_718).fract() * TAU;
    RgbImage::from_fn(SIDE, height, |x, y| {
        let (u, v) = (x as f32 / SIDE as f32, y as f32 / SIDE as f32);
        let band = ((u * rotation.cos() + v * rotation.sin()) * waves * TAU).sin();
        let ring = ((u - 0.5).hypot(v - 0.5) * waves * 9.0 + seed).cos();
        let grain = ((x * 73 + y * 151 + number as u32 * 31) % 17) as f32 / 170.0;
        let lightness = 0.5 + 0.22 * band + 0.18 * ring + grain;
        Rgb([0.0, 2.1, 4.2].map(|phase| {
            let color = 0.55 + 0.45 * (hue + phase + band * 0.5).cos();
            (lightness * color * 255.0).clamp(0.0, 255.0) as u8
        }))
    })
}
