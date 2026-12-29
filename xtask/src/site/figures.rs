use super::IMAGES;
use crate::{TaskResult, root};

const THEMES: [&str; 2] = ["light", "dark"];
const PIXELS_PER_POINT: usize = 2;
const FORMATS: [&str; 2] = ["png", "jpg"];

pub struct Figure {
    pub guide: &'static str,
    pub section: &'static str,
    pub images: &'static [(&'static str, &'static str)],
}

pub const TOP: &str = "";

pub const FIGURES: [Figure; 10] = [
    Figure {
        guide: "example",
        section: TOP,
        images: &[("example", "Sidebar, search, and photo mosaic")],
    },
    Figure {
        guide: "gallery",
        section: TOP,
        images: &[("wide", "Sidebar, panel with mosaic, and inspector")],
    },
    Figure {
        guide: "ui",
        section: "Buttons and choices",
        images: &[(
            "choices",
            "Buttons, segmented control, slider, meter, numbered mark, switch, and checkbox",
        )],
    },
    Figure {
        guide: "ui",
        section: "Text",
        images: &[
            (
                "writing",
                "Field, field with suggestions, text area, number field, search, and picker",
            ),
            (
                "suggestions",
                "Open suggestion list, with the second option highlighted",
            ),
        ],
    },
    Figure {
        guide: "ui",
        section: "What floats",
        images: &[
            ("dialog", "Dialog that asks for the name of a folder"),
            ("menu", "Menu open below the button"),
            ("notice", "Notice with progress and a Stop button"),
        ],
    },
    Figure {
        guide: "ui",
        section: "Window frame",
        images: &[
            ("medium", "Medium window, with sidebar and panel"),
            ("navigation", "Sidebar items, tabs, and path bar"),
        ],
    },
    Figure {
        guide: "ui",
        section: "Mosaic",
        images: &[
            ("mosaic", "Mosaic with captions and two selected items"),
            (
                "badges",
                "Badges on the photos and, on the item under the pointer, the actions",
            ),
            (
                "icons",
                "Icons in place of the photo, for items without an image",
            ),
            ("grid", "The same items in a grid, with equal tiles"),
            ("list", "The same items in a list"),
            ("columns", "The list with the columns the app chose"),
        ],
    },
    Figure {
        guide: "ui",
        section: "Zoomable image",
        images: &[
            (
                "viewer",
                "The whole image, with two annotations pinned to it",
            ),
            (
                "viewer-close-up",
                "The same image at actual size, with the annotations at the same spot",
            ),
            (
                "thumbnails",
                "Row of thumbnails, with a ring around the current photo",
            ),
        ],
    },
    Figure {
        guide: "ui",
        section: "Scrolling and waiting",
        images: &[(
            "waiting",
            "Progress, placeholder cards, scroll bar, and drop area",
        )],
    },
    Figure {
        guide: "ui",
        section: "Incoming files",
        images: &[("items", "Text, tags, properties, palette, and item cards")],
    },
];

pub fn photo(name: &str, description: &str) -> TaskResult<String> {
    let images: TaskResult<Vec<String>> = THEMES
        .iter()
        .map(|theme| {
            let image = with_extension(&format!("{name}-{theme}"))?;
            let (width, height) = dimensions(&image)?;
            Ok(format!(
                "<img class=\"in-{theme}\" src=\"images/{image}\" width=\"{width}\" \
                 height=\"{height}\" loading=\"lazy\" alt=\"{description}\">"
            ))
        })
        .collect();
    Ok(format!(
        "<figure class=\"photo\">{}</figure>",
        images?.concat()
    ))
}

pub fn motion(file: &str, name: &str, phrase: &str) -> TaskResult<String> {
    let images: TaskResult<Vec<String>> = THEMES
        .iter()
        .map(|theme| {
            let path = format!("motions/{file}-{theme}");
            let image = with_extension(&path)?;
            let (width, height) = dimensions(&image)?;
            exists(&format!("{path}.gif"))?;
            Ok(format!(
                "<img class=\"in-{theme}\" src=\"images/{image}\" \
                 data-animation=\"images/{path}.gif\" width=\"{width}\" height=\"{height}\" \
                 loading=\"lazy\" alt=\"\">"
            ))
        })
        .collect();
    Ok(format!(
        "<figure class=\"motion\"><div class=\"stage\">{}</div><figcaption>\
         <span><strong>{name}</strong>{phrase}</span>\
         <button class=\"button sweep\" type=\"button\" aria-label=\"Replay {name}\">Replay</button>\
         </figcaption></figure>",
        images?.concat()
    ))
}

fn with_extension(name: &str) -> TaskResult<String> {
    FORMATS
        .iter()
        .map(|format| format!("{name}.{format}"))
        .find(|file| exists(file).is_ok())
        .ok_or_else(|| format!("{IMAGES}/{name}: the image does not exist").into())
}

fn exists(name: &str) -> TaskResult<()> {
    if root().join(IMAGES).join(name).is_file() {
        Ok(())
    } else {
        Err(format!("{IMAGES}/{name}: the image does not exist").into())
    }
}

fn dimensions(name: &str) -> TaskResult<(usize, usize)> {
    let dimensions = imagesize::size(root().join(IMAGES).join(name))?;
    Ok((
        dimensions.width / PIXELS_PER_POINT,
        dimensions.height / PIXELS_PER_POINT,
    ))
}
