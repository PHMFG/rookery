use gpui::{Styled, Svg, px, svg};
use rookery_tokens::{Color, height};

use crate::appearance::to_hsla;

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
    OpenExternal => "abrir-fora",
    Action => "acao",
    Calendar => "agenda",
    Help => "ajuda",
    Sliders => "ajustes",
    Enlarge => "ampliar",
    Drag => "arrastar",
    Refresh => "atualizar",
    Audio => "audio",
    Alert => "aviso",
    Down => "baixo",
    Sidebar => "barra",
    Library => "biblioteca",
    LibraryFilled => "biblioteca-cheio",
    Blocks => "blocos",
    Lock => "bloquear",
    Search => "buscar",
    Check => "certo",
    Up => "cima",
    Quote => "citacao",
    Code => "codigo",
    Connect => "conectar",
    Gear => "configuracoes",
    Chat => "conversa",
    ChatFilled => "conversa-cheio",
    Copy => "copiar",
    Color => "cor",
    Undo => "desfazer",
    Right => "direita",
    Duplicate => "duplicado",
    Edit => "editar",
    Inbox => "entrada",
    InboxFilled => "entrada-cheio",
    Send => "enviar",
    Left => "esquerda",
    Star => "estrela",
    StarFilled => "estrela-cheio",
    Tag => "etiqueta",
    TagFilled => "etiqueta-cheio",
    Export => "exportar",
    Close => "fechar",
    CloseSmall => "fechar-16",
    Filter => "filtro",
    Pin => "fixar",
    PinFilled => "fixar-cheio",
    Font => "fonte",
    Grid => "grade",
    Image => "imagem",
    Import => "importar",
    Info => "info",
    Home => "inicio",
    HomeFilled => "inicio-cheio",
    Line => "linha",
    Link => "link",
    List => "lista",
    Trash => "lixeira",
    TrashFilled => "lixeira-cheio",
    Plus => "mais",
    Minus => "menos",
    Microphone => "microfone",
    Model => "modelo",
    Model3d => "modelo-3d",
    Mosaic => "mosaico",
    Browser => "navegador",
    Note => "nota",
    NoteFilled => "nota-cheio",
    Hide => "ocultar",
    Options => "opcoes",
    Sort => "ordem",
    Stop => "parar",
    Folder => "pasta",
    FolderFilled => "pasta-cheio",
    SmartFolder => "pasta-inteligente",
    Pause => "pausar",
    Person => "pessoa",
    Recent => "recente",
    RecentFilled => "recente-cheio",
    Cut => "recortar",
    Redo => "refazer",
    Seed => "semente",
    Meaning => "significado",
    Bell => "sino",
    BellFilled => "sino-cheio",
    Table => "tabela",
    Task => "tarefa",
    Heading => "titulo",
    Play => "tocar",
    Show => "ver",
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
            .size(px(side))
            .text_color(to_hsla(color))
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
