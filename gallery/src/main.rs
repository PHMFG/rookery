#![doc = include_str!("../../docs/public/gallery.md")]

mod components;
mod image_page;
mod measurement;
mod motions;
mod shelf;
mod window;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use gpui::App;
use rookery_cli::create_sample;
use rookery_measure::Measurement;
use rookery_store::{Author, Library};
use window::View;

const USAGE: &str = "usage: gallery [--measure | --create-only | --components | --motions | --image] [--dark] [--items N] [--folder PATH]";
const NAME: &str = "gallery";
const ITEMS: usize = 100_000;

pub(crate) struct Invocation {
    pub folder: PathBuf,
    pub items: usize,
    pub measure: bool,
    pub create_only: bool,
    pub view: View,
    pub dark: bool,
}

fn main() -> ExitCode {
    let measurement = Measurement::new(NAME);
    let Some(invocation) = parse(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match show(invocation, measurement) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn show(invocation: Invocation, measurement: Measurement) -> Result<(), Box<dyn Error>> {
    prepare(&invocation)?;
    if invocation.create_only {
        return Ok(());
    }
    let is_measuring = invocation.measure;
    let open = move |cx: &mut App| window::open(invocation, cx);
    if is_measuring {
        measurement.run(open, measurement::steps)?;
    } else {
        gpui_platform::application().run(open);
    }
    Ok(())
}

fn prepare(invocation: &Invocation) -> Result<(), rookery_store::Error> {
    let author = Author::screen(NAME);
    let ready = Library::open(&invocation.folder, author.clone())
        .and_then(|library| library.reader()?.total())
        .is_ok_and(|added| added >= invocation.items);
    if !ready {
        create_sample(&invocation.folder, author, invocation.items, &|_, _| {})?;
    }
    Ok(())
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Option<Invocation> {
    let mut invocation = Invocation {
        folder: std::env::temp_dir().join("rookery-gallery/library"),
        items: ITEMS,
        measure: false,
        create_only: false,
        view: View::Mosaic,
        dark: false,
    };
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--measure" => invocation.measure = true,
            "--create-only" => invocation.create_only = true,
            "--components" => invocation.view = View::Components,
            "--motions" => invocation.view = View::Motions,
            "--image" => invocation.view = View::Image,
            "--dark" => invocation.dark = true,
            "--items" => invocation.items = arguments.next()?.parse().ok()?,
            "--folder" => invocation.folder = arguments.next()?.into(),
            _ => return None,
        }
    }
    Some(invocation)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use rookery_ui::TileSource;

    use super::*;
    use crate::motions::photos::Birds;

    fn words(text: &str) -> impl Iterator<Item = String> {
        text.split_whitespace().map(String::from)
    }

    #[test]
    fn no_argument_opens_a_hundred_thousand_items() {
        let invocation = parse(words("")).unwrap();
        assert_eq!((invocation.items, invocation.measure), (100_000, false));
    }

    #[test]
    fn test_library_stays_outside_protected_folders() {
        let invocation = parse(words("")).unwrap();
        assert!(invocation.folder.starts_with(std::env::temp_dir()));
    }

    #[test]
    fn photos_open_and_the_tile_has_their_shape() {
        let birds = Birds::new(0..18);
        let names: BTreeSet<String> = (0..birds.total()).map(|photo| birds.name(photo)).collect();
        assert_eq!(names.len(), birds.total());
        for photo in 0..birds.total() {
            let pixels = image::load_from_memory(&birds.thumbnail(photo).unwrap()).unwrap();
            assert!(pixels.width() >= 480, "{}", birds.name(photo));
            let shape = pixels.height() as f32 / pixels.width() as f32;
            assert_eq!(birds.tile(photo).height, shape, "{}", birds.name(photo));
        }
    }

    #[test]
    fn the_thirty_two_motions_of_the_book_are_in_the_gallery() {
        let book = include_str!("../../docs/DESIGN.md");
        let (_, motions) = book.split_once("### Family: sweep").unwrap();
        let (motions, _) = motions.split_once("### Rules").unwrap();
        let in_book: BTreeSet<&str> = motions
            .lines()
            .filter_map(|line| line.strip_prefix("**")?.split_once(".**"))
            .map(|(name, _)| name)
            .collect();
        let in_gallery: BTreeSet<&str> = motions::SCENES.iter().map(|scene| scene.name).collect();
        assert_eq!(in_book.len(), 32);
        assert_eq!(in_gallery, in_book);
    }

    #[test]
    fn unknown_argument_shows_the_usage() {
        assert!(parse(words("--mesure")).is_none());
        assert!(parse(words("--items many")).is_none());
    }
}
