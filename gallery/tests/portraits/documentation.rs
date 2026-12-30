use std::fs;
use std::path::{Path, PathBuf};

use gpui::{AnyView, App, AppContext, Window};
use rookery_ui::{TileSource, ViewMode};

use crate::components::{Components, Example, Subject};
use crate::files::{save_image, trim_bottom};
use crate::motions::photos::Birds;
use crate::{
    OVER_JABIRU, TYPE_SA, album, capture, capture_after, image_viewer, strips, with_badges,
    with_birds, with_columns, with_dialog, with_icons, with_menu, with_modal, with_notice,
    with_suggestions, with_thumbnails,
};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/public/images");
const TEXT_COLUMN_WIDTH: f32 = 672.0;
const EXTRA: f32 = 1600.0;
const BOTTOM_MARGIN: u32 = 24;
const PHOTOS: usize = 18;

const SUBJECTS: [(&str, &[Subject]); 5] = [
    ("choices", &[Subject::Choices]),
    ("writing", &[Subject::Writing]),
    ("navigation", &[Subject::Navigation]),
    ("items", &[Subject::Items]),
    ("waiting", &[Subject::Waiting]),
];

pub(crate) fn illustrate() {
    let folder = Path::new(FOLDER);
    fs::create_dir_all(folder).expect("the images folder is writable");
    if std::env::var("STRIP").is_err() {
        illustrate_components(folder);
        illustrate_example(folder);
    }
    strips::animate(&folder.join("motions"));
    println!("images in {}", folder.display());
}

fn illustrate_components(folder: &Path) {
    for (name, subjects) in SUBJECTS {
        for (image, suffix) in capture((TEXT_COLUMN_WIDTH, EXTRA), move |window, cx| {
            cx.new(|cx| Components::new(subjects, window, cx)).into()
        }) {
            save_image(
                &trim_bottom(&image, BOTTOM_MARGIN),
                folder,
                &format!("{name}-{suffix}"),
            );
        }
    }
    illustrate_one(folder, "menu", (TEXT_COLUMN_WIDTH, 232.0), with_menu);
    illustrate_one(folder, "dialog", (TEXT_COLUMN_WIDTH, 320.0), with_dialog);
    illustrate_one(folder, "modal", (TEXT_COLUMN_WIDTH, 480.0), with_modal);
    illustrate_one(folder, "notice", (TEXT_COLUMN_WIDTH, 120.0), with_notice);
    illustrate_one(
        folder,
        "mosaic",
        (TEXT_COLUMN_WIDTH, 480.0),
        |window, cx| with_birds(window, cx, ViewMode::Mosaic),
    );
    for (image, suffix) in capture_after((TEXT_COLUMN_WIDTH, 320.0), &TYPE_SA, with_suggestions) {
        save_image(&image, folder, &format!("suggestions-{suffix}"));
    }
    for (image, suffix) in capture_after((TEXT_COLUMN_WIDTH, 480.0), &OVER_JABIRU, with_badges) {
        save_image(&image, folder, &format!("badges-{suffix}"));
    }
    illustrate_one(folder, "icons", (TEXT_COLUMN_WIDTH, 480.0), |window, cx| {
        with_icons(window, cx, ViewMode::Mosaic)
    });
    illustrate_one(folder, "grid", (TEXT_COLUMN_WIDTH, 480.0), |window, cx| {
        with_birds(window, cx, ViewMode::Grid)
    });
    illustrate_one(folder, "list", (TEXT_COLUMN_WIDTH, 320.0), |window, cx| {
        with_birds(window, cx, ViewMode::List)
    });
    illustrate_one(
        folder,
        "thumbnails",
        (TEXT_COLUMN_WIDTH, 88.0),
        with_thumbnails,
    );
    illustrate_one(folder, "columns", (TEXT_COLUMN_WIDTH, 320.0), with_columns);
    for (name, zoom) in image_viewer::ZOOMS {
        for (image, suffix) in image_viewer::capture(zoom) {
            save_image(&image, folder, &format!("{name}-{suffix}"));
        }
    }
    for (name, width) in [("wide", 1180.0), ("medium", 840.0), ("compact", 400.0)] {
        illustrate_one(folder, name, (width, 420.0), |_, cx| {
            cx.new(Example::new).into()
        });
    }
}

fn illustrate_one(
    folder: &Path,
    name: &str,
    size: (f32, f32),
    build: fn(&mut Window, &mut App) -> AnyView,
) {
    for (image, suffix) in capture(size, build) {
        save_image(&image, folder, &format!("{name}-{suffix}"));
    }
}

fn illustrate_example(folder: &Path) {
    let temporary = tempfile::tempdir().expect("the temporary folder is writable");
    let photos = temporary.path().join("photos");
    save_birds(&photos);
    let paths: &'static (PathBuf, PathBuf) =
        Box::leak(Box::new((temporary.path().join("library"), photos)));
    for (image, suffix) in capture((1040.0, 640.0), move |window, cx| {
        album::root(paths.0.clone(), paths.1.clone(), window, cx).into()
    }) {
        save_image(&image, folder, &format!("example-{suffix}"));
    }
}

fn save_birds(photos: &Path) {
    fs::create_dir(photos).expect("the temporary folder is writable");
    let birds = Birds::new(0..PHOTOS);
    for index in 0..PHOTOS {
        let photo = birds
            .thumbnail(index)
            .expect("the photo comes with the gallery");
        fs::write(photos.join(birds.name(index)), photo).expect("the temporary folder is writable");
    }
}
