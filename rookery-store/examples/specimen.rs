use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgb, RgbImage};
use rookery_store::{Author, FileKind, Library, Query, Rating, Rule, Spot};

const COLORS: [(&str, [u8; 3]); 4] = [
    ("jay.png", [40, 60, 90]),
    ("pine.png", [60, 110, 60]),
    ("jabiru.png", [200, 60, 50]),
    ("nest.png", [180, 140, 90]),
];

fn main() -> Result<(), Box<dyn Error>> {
    let destination = std::env::args()
        .nth(1)
        .ok_or("give the destination folder")?;
    let destination = Path::new(&destination);
    if destination.exists() {
        return Err("the destination folder already exists".into());
    }
    let workshop = destination.with_extension("workshop");
    fs::create_dir(&workshop)?;
    let assembled = build(destination, &workshop);
    fs::remove_dir_all(&workshop)?;
    assembled
}

fn build(destination: &Path, workshop: &Path) -> Result<(), Box<dyn Error>> {
    let mut library = Library::open_or_create(destination, Author::screen("specimen"))?;
    let mut items = Vec::new();
    for (name, color) in COLORS {
        items.push(library.add(&photo(workshop, name, color)?)?.item());
    }
    let note = write(workshop, "note.txt", "The jay hides the pine nut.")?;
    items.push(library.add(&note)?.item());
    let new = write(
        workshop,
        "note.txt",
        "The jay hides the pine nut and forgets where.",
    )?;
    let new = Library::prepare(destination, &new)?;
    library.replace_content(items[4], &new)?;

    let birds = library.create_folder("Birds", None)?;
    let blues = library.create_folder("Blue ones", Some(birds))?;
    library.add_to_folder(&items[..1], blues)?;
    library.add_to_folder(&items[2..3], birds)?;
    library.add_tags(&items[..3], &["Paraná"])?;
    library.add_tags(&items[..1], &["blue"])?;
    library.set_rating(&items[..2], Rating::MAX)?;
    library.set_note(items[0], "Seen high up in the araucaria")?;
    library.set_source_url(items[0], "https://example.com/jay")?;
    let query = Query::default()
        .with(Rule::FileKind(FileKind::Image))
        .with(Rule::Tag("Paraná".into()));
    library.save_query("Images from Paraná", &query)?;
    library.set_data("width", b"320")?;
    library.move_to_trash(&items[3..4])?;
    library.rename(items[1], "araucaria.png")?;
    let point = Spot::new(0.5, 0.25).ok_or("the spot is inside the image")?;
    library.create_annotation(items[0], point, "The beak is blue")?;
    Ok(())
}

fn photo(workshop: &Path, name: &str, color: [u8; 3]) -> Result<PathBuf, Box<dyn Error>> {
    let path = workshop.join(name);
    RgbImage::from_pixel(96, 64, Rgb(color)).save(&path)?;
    Ok(path)
}

fn write(workshop: &Path, name: &str, content: &str) -> Result<PathBuf, Box<dyn Error>> {
    let path = workshop.join(name);
    fs::write(&path, content)?;
    Ok(path)
}
