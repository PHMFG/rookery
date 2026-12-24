use serde::{Deserialize, Serialize};

const IMAGES: [&str; 16] = [
    "jpg", "jpeg", "png", "webp", "gif", "avif", "heic", "heif", "tif", "tiff", "bmp", "svg",
    "ico", "psd", "jxl", "raw",
];
const VIDEOS: [&str; 6] = ["mp4", "mov", "m4v", "webm", "mkv", "avi"];
const AUDIOS: [&str; 8] = ["mp3", "wav", "m4a", "flac", "ogg", "opus", "aiff", "aac"];
const FONTS: [&str; 5] = ["ttf", "otf", "woff", "woff2", "ttc"];
const MODELS: [&str; 7] = ["glb", "gltf", "obj", "stl", "fbx", "usdz", "3mf"];
const DOCUMENTS: [&str; 5] = ["pdf", "txt", "md", "rtf", "epub"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    #[serde(rename = "outro")]
    Other,
    #[serde(rename = "imagem")]
    Image,
    Video,
    Audio,
    #[serde(rename = "fonte")]
    Font,
    #[serde(rename = "modelo3d")]
    Model3d,
    #[serde(rename = "documento")]
    Document,
}

impl FileKind {
    pub const ALL: [Self; 7] = [
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Font,
        Self::Model3d,
        Self::Document,
        Self::Other,
    ];

    pub fn from_extension(extension: &str) -> Self {
        let extension = extension.to_ascii_lowercase();
        let is_one_of = |list: &[&str]| list.contains(&extension.as_str());
        if is_one_of(&IMAGES) {
            Self::Image
        } else if is_one_of(&VIDEOS) {
            Self::Video
        } else if is_one_of(&AUDIOS) {
            Self::Audio
        } else if is_one_of(&FONTS) {
            Self::Font
        } else if is_one_of(&MODELS) {
            Self::Model3d
        } else if is_one_of(&DOCUMENTS) {
            Self::Document
        } else {
            Self::Other
        }
    }

    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Other => 0,
            Self::Image => 1,
            Self::Video => 2,
            Self::Audio => 3,
            Self::Font => 4,
            Self::Model3d => 5,
            Self::Document => 6,
        }
    }

    pub(crate) fn from_code(code: u8) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.code() == code)
            .unwrap_or(Self::Other)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    #[serde(rename = "inteiro")]
    Intact,
    #[serde(rename = "sem_previa")]
    NoPreview,
    #[serde(rename = "danificado")]
    Damaged,
    #[serde(rename = "sumiu")]
    Missing,
    #[serde(rename = "alterado")]
    Altered,
}

impl Condition {
    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Intact => 0,
            Self::NoPreview => 1,
            Self::Damaged => 2,
            Self::Missing => 3,
            Self::Altered => 4,
        }
    }

    pub(crate) const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::NoPreview,
            2 => Self::Damaged,
            3 => Self::Missing,
            4 => Self::Altered,
            _ => Self::Intact,
        }
    }
}
