use gpui::{Styled, Svg, px, svg};
use rookery_tokens::{Color, height};

use crate::appearance::tinta;

macro_rules! icones {
    ($($nome:ident => $arquivo:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icone {
            $($nome,)*
            Proprio(&'static [u8]),
        }

        impl Icone {
            pub const TODOS: &'static [Self] = &[$(Self::$nome,)*];

            fn svg(self) -> &'static [u8] {
                match self {
                    $(Self::$nome => {
                        include_bytes!(concat!("../icons/", $arquivo, ".svg"))
                    })*
                    Self::Proprio(svg) => svg,
                }
            }
        }
    };
}

icones! {
    AbrirFora => "abrir-fora",
    Acao => "acao",
    Agenda => "agenda",
    Ajuda => "ajuda",
    Ajustes => "ajustes",
    Ampliar => "ampliar",
    Arrastar => "arrastar",
    Atualizar => "atualizar",
    Audio => "audio",
    Aviso => "aviso",
    Baixo => "baixo",
    Barra => "barra",
    Biblioteca => "biblioteca",
    BibliotecaCheio => "biblioteca-cheio",
    Blocos => "blocos",
    Bloquear => "bloquear",
    Buscar => "buscar",
    Certo => "certo",
    Cima => "cima",
    Citacao => "citacao",
    Codigo => "codigo",
    Conectar => "conectar",
    Configuracoes => "configuracoes",
    Conversa => "conversa",
    ConversaCheio => "conversa-cheio",
    Copiar => "copiar",
    Cor => "cor",
    Desfazer => "desfazer",
    Direita => "direita",
    Duplicado => "duplicado",
    Editar => "editar",
    Entrada => "entrada",
    EntradaCheio => "entrada-cheio",
    Enviar => "enviar",
    Esquerda => "esquerda",
    Estrela => "estrela",
    EstrelaCheio => "estrela-cheio",
    Etiqueta => "etiqueta",
    EtiquetaCheio => "etiqueta-cheio",
    Exportar => "exportar",
    Fechar => "fechar",
    FecharPequeno => "fechar-16",
    Filtro => "filtro",
    Fixar => "fixar",
    FixarCheio => "fixar-cheio",
    Fonte => "fonte",
    Grade => "grade",
    Imagem => "imagem",
    Importar => "importar",
    Info => "info",
    Inicio => "inicio",
    InicioCheio => "inicio-cheio",
    Linha => "linha",
    Link => "link",
    Lista => "lista",
    Lixeira => "lixeira",
    LixeiraCheio => "lixeira-cheio",
    Mais => "mais",
    Menos => "menos",
    Microfone => "microfone",
    Modelo => "modelo",
    Modelo3d => "modelo-3d",
    Mosaico => "mosaico",
    Navegador => "navegador",
    Nota => "nota",
    NotaCheio => "nota-cheio",
    Ocultar => "ocultar",
    Opcoes => "opcoes",
    Ordem => "ordem",
    Parar => "parar",
    Pasta => "pasta",
    PastaCheio => "pasta-cheio",
    PastaInteligente => "pasta-inteligente",
    Pausar => "pausar",
    Pessoa => "pessoa",
    Recente => "recente",
    RecenteCheio => "recente-cheio",
    Recortar => "recortar",
    Refazer => "refazer",
    Semente => "semente",
    Significado => "significado",
    Sino => "sino",
    SinoCheio => "sino-cheio",
    Tabela => "tabela",
    Tarefa => "tarefa",
    Titulo => "titulo",
    Tocar => "tocar",
    Ver => "ver",
    Video => "video",
}

impl Icone {
    pub fn cheio(self) -> Self {
        match self {
            Self::Biblioteca => Self::BibliotecaCheio,
            Self::Conversa => Self::ConversaCheio,
            Self::Entrada => Self::EntradaCheio,
            Self::Estrela => Self::EstrelaCheio,
            Self::Etiqueta => Self::EtiquetaCheio,
            Self::Fixar => Self::FixarCheio,
            Self::Inicio => Self::InicioCheio,
            Self::Lixeira => Self::LixeiraCheio,
            Self::Nota => Self::NotaCheio,
            Self::Pasta => Self::PastaCheio,
            Self::Recente => Self::RecenteCheio,
            Self::Sino => Self::SinoCheio,
            outro => outro,
        }
    }

    pub(crate) fn desenhar(self, cor: Color) -> Svg {
        self.no_tamanho(height::ICON, cor)
    }

    pub(crate) fn no_tamanho(self, lado: f32, cor: Color) -> Svg {
        svg()
            .data(self.svg())
            .flex_none()
            .size(px(lado))
            .text_color(tinta(cor))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todo_icone_tem_um_desenho_de_uma_cor_so() {
        for icone in Icone::TODOS {
            let desenho = std::str::from_utf8(icone.svg()).unwrap();
            assert!(desenho.contains("currentColor"), "{icone:?}");
            assert_eq!(desenho.matches("<path").count(), 1, "{icone:?}");
        }
    }

    #[test]
    fn versao_cheia_so_troca_quem_tem_uma() {
        assert_eq!(Icone::Pasta.cheio(), Icone::PastaCheio);
        assert_eq!(Icone::Buscar.cheio(), Icone::Buscar);
    }
}
