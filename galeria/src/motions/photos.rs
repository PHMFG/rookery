use std::sync::{Arc, LazyLock};

use gpui::{
    App, Bounds, Corners, IntoElement, Pixels, RenderImage, RenderOnce, Styled, Window, canvas,
    fill, point, px, size,
};
use image::{Frame, ImageFormat, RgbaImage};
use rookery_tokens::{Color, radius};
use rookery_ui::{Tile, TileSource, to_hsla};

pub(super) const CORES: [Color; 6] = [
    Color::hex(0x3A5F8A),
    Color::hex(0x8A5A3A),
    Color::hex(0x4F7A4A),
    Color::hex(0xB08A3C),
    Color::hex(0x6A4A7A),
    Color::hex(0x2F6F73),
];

const ALTO: f32 = 0.0;
const MEIO: f32 = 0.5;

struct Ave {
    nome: &'static str,
    cor: Color,
    foco: f32,
    jpeg: &'static [u8],
}

macro_rules! ave {
    ($nome:literal, $cor:literal, $foco:expr) => {
        Ave {
            nome: concat!($nome, ".jpg"),
            cor: Color::hex($cor),
            foco: $foco,
            jpeg: include_bytes!(concat!("../../fotos/", $nome, ".jpg")),
        }
    };
}

const AVES: [Ave; 18] = [
    ave!("gralha-azul", 0x5C6751, MEIO),
    ave!("tuiuiu", 0x7E6E50, ALTO),
    ave!("araucaria", 0x9C9B9A, MEIO),
    ave!("bem-te-vi", 0x918B85, MEIO),
    ave!("beija-flor", 0x385124, MEIO),
    ave!("martim-pescador", 0x828C45, MEIO),
    ave!("tucano-toco", 0x393726, MEIO),
    ave!("arara-caninde", 0x7A8C8E, MEIO),
    ave!("joao-de-barro", 0x5B6D8D, MEIO),
    ave!("guara", 0xC2ADAA, MEIO),
    ave!("colhereiro", 0x7292C6, MEIO),
    ave!("canario", 0x5C7EA8, MEIO),
    ave!("coruja", 0x78716E, MEIO),
    ave!("garca", 0x636158, MEIO),
    ave!("quero-quero", 0x6B6C58, MEIO),
    ave!("sabia", 0x5679B8, MEIO),
    ave!("cardeal", 0xA5C6DD, MEIO),
    ave!("saira", 0x807E65, MEIO),
];

struct Revelada {
    proporcao: f32,
    imagem: Arc<RenderImage>,
}

static REVELADAS: LazyLock<Vec<Revelada>> = LazyLock::new(|| AVES.iter().map(revelar).collect());

fn revelar(ave: &Ave) -> Revelada {
    let mut pontos = image::load_from_memory_with_format(ave.jpeg, ImageFormat::Jpeg)
        .map_or_else(|_| RgbaImage::new(1, 1), |foto| foto.into_rgba8());
    for ponto in pontos.pixels_mut() {
        ponto.0.swap(0, 2);
    }
    Revelada {
        proporcao: pontos.height() as f32 / pontos.width() as f32,
        imagem: Arc::new(RenderImage::new(vec![Frame::new(pontos)])),
    }
}

fn ave(numero: usize) -> &'static Ave {
    &AVES[numero % AVES.len()]
}

fn revelada(numero: usize) -> &'static Revelada {
    &REVELADAS[numero % AVES.len()]
}

pub(crate) struct Aves {
    numeros: Vec<usize>,
}

impl Aves {
    pub fn novas(numeros: impl IntoIterator<Item = usize>) -> Arc<Self> {
        Arc::new(Self {
            numeros: numeros.into_iter().collect(),
        })
    }
}

impl TileSource for Aves {
    fn total(&self) -> usize {
        self.numeros.len()
    }

    fn tile(&self, indice: usize) -> Tile {
        let numero = self.numeros[indice];
        Tile {
            width: 1.0,
            height: revelada(numero).proporcao,
            color: ave(numero).cor,
        }
    }

    fn thumbnail(&self, indice: usize) -> Option<Vec<u8>> {
        Some(ave(self.numeros[indice]).jpeg.to_vec())
    }

    fn name(&self, indice: usize) -> String {
        ave(self.numeros[indice]).nome.to_owned()
    }

    fn format(&self, _indice: usize) -> String {
        "JPG".to_owned()
    }
}

#[derive(IntoElement)]
pub(crate) struct Foto {
    numero: usize,
    altura: f32,
    raio: f32,
}

impl Foto {
    pub fn nova(numero: usize, altura: f32) -> Self {
        Self {
            numero,
            altura,
            raio: radius::CONTROL,
        }
    }

    pub fn sem_canto(mut self) -> Self {
        self.raio = 0.0;
        self
    }

    pub fn cor(numero: usize) -> Color {
        ave(numero).cor
    }
}

impl RenderOnce for Foto {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        let foco = ave(self.numero).foco;
        let Revelada { proporcao, imagem } = revelada(self.numero);
        canvas(
            |_, _, _| (),
            move |area, (), janela, _| {
                let inteira = cobrindo(area, *proporcao, foco);
                let cantos = Corners::all(px(self.raio));
                let _sem_espaco_na_gpu =
                    janela.paint_image(area, inteira, cantos, imagem.clone(), 0, false);
            },
        )
        .w_full()
        .h(px(self.altura))
    }
}

fn cobrindo(area: Bounds<Pixels>, proporcao: f32, foco: f32) -> Bounds<Pixels> {
    let largura = area.size.width.max(area.size.height / proporcao);
    let inteira = size(largura, largura * proporcao);
    let sobra = point(
        (inteira.width - area.size.width) / 2.0,
        (inteira.height - area.size.height) * foco,
    );
    Bounds::new(area.origin - sobra, inteira)
}

const PASSARO: [&str; 16] = [
    "......####......",
    ".....######.....",
    "....##o####.....",
    "..#########.....",
    ".....#######....",
    ".....########...",
    "....##########..",
    "....###########.",
    "....############",
    ".....###########",
    ".....#########..",
    "......#######...",
    ".......####.....",
    ".......#..#.....",
    ".......#..#.....",
    "......##.##.....",
];

#[derive(IntoElement)]
pub(super) struct Passaro {
    pub cor: Color,
    pub olho: Color,
}

impl RenderOnce for Passaro {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        let lado = 8.0;
        canvas(
            |_, _, _| (),
            move |area, (), janela, _| {
                for (linha, desenho) in PASSARO.iter().enumerate() {
                    for (coluna, marca) in desenho.chars().enumerate() {
                        let cor = match marca {
                            '#' => self.cor,
                            'o' => self.olho,
                            _ => continue,
                        };
                        let canto = point(px(coluna as f32 * lado), px(linha as f32 * lado));
                        let bloco =
                            gpui::Bounds::new(area.origin + canto, size(px(lado), px(lado)));
                        janela.paint_quad(fill(bloco, to_hsla(cor)));
                    }
                }
            },
        )
        .size(px(lado * PASSARO.len() as f32))
    }
}
