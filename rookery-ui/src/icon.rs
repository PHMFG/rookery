use gpui::{App, Bounds, Pixels, SharedString, Styled, Svg, TransformationMatrix, Window, svg};
use rookery_tokens::{Color, height};

use crate::appearance::to_hsla;
use crate::scale::scaled;

macro_rules! icons {
    ($($name:ident => $file:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($name,)*
            Custom(&'static [u8]),
        }

        impl Icon {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];

            fn svg(self) -> &'static [u8] {
                match self {
                    $(Self::$name => {
                        include_bytes!(concat!("../icons/", $file, ".svg"))
                    })*
                    Self::Custom(svg) => svg,
                }
            }
        }
    };
}

icons! {
    OpenExternal => "open-external",
    Action => "action",
    Calendar => "calendar",
    Help => "help",
    Sliders => "sliders",
    Enlarge => "enlarge",
    Drag => "drag",
    Refresh => "refresh",
    Audio => "audio",
    Alert => "alert",
    Down => "down",
    Sidebar => "sidebar",
    Library => "library",
    LibraryFilled => "library-filled",
    Blocks => "blocks",
    Lock => "lock",
    Search => "search",
    Check => "check",
    Up => "up",
    Quote => "quote",
    Code => "code",
    Connect => "connect",
    Gear => "gear",
    Chat => "chat",
    ChatFilled => "chat-filled",
    Copy => "copy",
    Color => "color",
    Undo => "undo",
    Right => "right",
    Duplicate => "duplicate",
    Edit => "edit",
    Inbox => "inbox",
    InboxFilled => "inbox-filled",
    Send => "send",
    Left => "left",
    Star => "star",
    StarFilled => "star-filled",
    Tag => "tag",
    TagFilled => "tag-filled",
    Export => "export",
    Close => "close",
    CloseSmall => "close-small",
    Filter => "filter",
    Pin => "pin",
    PinFilled => "pin-filled",
    Font => "font",
    Grid => "grid",
    Image => "image",
    Import => "import",
    Info => "info",
    Home => "home",
    HomeFilled => "home-filled",
    Line => "line",
    Link => "link",
    List => "list",
    Trash => "trash",
    TrashFilled => "trash-filled",
    Plus => "plus",
    Minus => "minus",
    Microphone => "microphone",
    Model => "model",
    Model3d => "model3d",
    Mosaic => "mosaic",
    Browser => "browser",
    Note => "note",
    NoteFilled => "note-filled",
    Hide => "hide",
    Options => "options",
    Sort => "sort",
    Stop => "stop",
    Folder => "folder",
    FolderFilled => "folder-filled",
    SmartFolder => "smart-folder",
    Pause => "pause",
    Person => "person",
    Recent => "recent",
    RecentFilled => "recent-filled",
    Cut => "cut",
    Redo => "redo",
    Seed => "seed",
    Meaning => "meaning",
    Bell => "bell",
    BellFilled => "bell-filled",
    Table => "table",
    Task => "task",
    Heading => "heading",
    Play => "play",
    Show => "show",
    Video => "video",
}

impl Icon {
    pub fn filled(self) -> Self {
        match self {
            Self::Library => Self::LibraryFilled,
            Self::Chat => Self::ChatFilled,
            Self::Inbox => Self::InboxFilled,
            Self::Star => Self::StarFilled,
            Self::Tag => Self::TagFilled,
            Self::Pin => Self::PinFilled,
            Self::Home => Self::HomeFilled,
            Self::Trash => Self::TrashFilled,
            Self::Note => Self::NoteFilled,
            Self::Folder => Self::FolderFilled,
            Self::Recent => Self::RecentFilled,
            Self::Bell => Self::BellFilled,
            other => other,
        }
    }

    pub(crate) fn draw(self, color: Color) -> Svg {
        self.at_size(height::ICON, color)
    }

    pub(crate) fn at_size(self, side: f32, color: Color) -> Svg {
        svg()
            .data(self.svg())
            .flex_none()
            .size(scaled(side))
            .text_color(to_hsla(color))
    }

    pub(crate) fn paint(self, place: Bounds<Pixels>, color: Color, window: &mut Window, cx: &App) {
        let drawing = self.svg();
        let key = SharedString::from(format!("rookery-icon-{:p}", drawing.as_ptr()));
        let _no_gpu_space = window.paint_svg(
            place,
            key,
            Some(drawing),
            TransformationMatrix::unit(),
            to_hsla(color),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_a_single_color_drawing() {
        for icon in Icon::ALL {
            let drawing = std::str::from_utf8(icon.svg()).unwrap();
            assert!(drawing.contains("currentColor"), "{icon:?}");
            assert_eq!(drawing.matches("<path").count(), 1, "{icon:?}");
        }
    }

    #[test]
    fn filled_variant_only_swaps_those_that_have_one() {
        assert_eq!(Icon::Folder.filled(), Icon::FolderFilled);
        assert_eq!(Icon::Search.filled(), Icon::Search);
    }
}
