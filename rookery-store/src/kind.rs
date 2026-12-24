use serde::{Deserialize, Serialize};

const IMAGENS: [&str; 16] = [
    "jpg", "jpeg", "png", "webp", "gif", "avif", "heic", "heif", "tif", "tiff", "bmp", "svg",
    "ico", "psd", "jxl", "raw",
];
const VIDEOS: [&str; 6] = ["mp4", "mov", "m4v", "webm", "mkv", "avi"];
const AUDIOS: [&str; 8] = ["mp3", "wav", "m4a", "flac", "ogg", "opus", "aiff", "aac"];
const FONTES: [&str; 5] = ["ttf", "otf", "woff", "woff2", "ttc"];
const MODELOS: [&str; 7] = ["glb", "gltf", "obj", "stl", "fbx", "usdz", "3mf"];
const DOCUMENTOS: [&str; 5] = ["pdf", "txt", "md", "rtf", "epub"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Outro,
    Imagem,
    Video,
    Audio,
    Fonte,
    Modelo3d,
    Documento,
}

impl Tipo {
    pub const TODOS: [Self; 7] = [
        Self::Imagem,
        Self::Video,
        Self::Audio,
        Self::Fonte,
        Self::Modelo3d,
        Self::Documento,
        Self::Outro,
    ];

    pub fn da_extensao(extensao: &str) -> Self {
        let extensao = extensao.to_ascii_lowercase();
        let em = |lista: &[&str]| lista.contains(&extensao.as_str());
        if em(&IMAGENS) {
            Self::Imagem
        } else if em(&VIDEOS) {
            Self::Video
        } else if em(&AUDIOS) {
            Self::Audio
        } else if em(&FONTES) {
            Self::Fonte
        } else if em(&MODELOS) {
            Self::Modelo3d
        } else if em(&DOCUMENTOS) {
            Self::Documento
        } else {
            Self::Outro
        }
    }

    pub(crate) const fn codigo(self) -> u8 {
        match self {
            Self::Outro => 0,
            Self::Imagem => 1,
            Self::Video => 2,
            Self::Audio => 3,
            Self::Fonte => 4,
            Self::Modelo3d => 5,
            Self::Documento => 6,
        }
    }

    pub(crate) fn do_codigo(codigo: u8) -> Self {
        Self::TODOS
            .into_iter()
            .find(|tipo| tipo.codigo() == codigo)
            .unwrap_or(Self::Outro)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    Inteiro,
    SemPrevia,
    Danificado,
    Sumiu,
    Alterado,
}

impl Situacao {
    pub(crate) const fn codigo(self) -> u8 {
        match self {
            Self::Inteiro => 0,
            Self::SemPrevia => 1,
            Self::Danificado => 2,
            Self::Sumiu => 3,
            Self::Alterado => 4,
        }
    }

    pub(crate) const fn do_codigo(codigo: u8) -> Self {
        match codigo {
            1 => Self::SemPrevia,
            2 => Self::Danificado,
            3 => Self::Sumiu,
            4 => Self::Alterado,
            _ => Self::Inteiro,
        }
    }
}
