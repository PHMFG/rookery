use std::io::Cursor;
use std::sync::Arc;

use gpui::{App, IntoElement, RenderOnce, Styled, Window, canvas, fill, point, px, size};
use image::{ImageFormat, Rgb, RgbImage};
use rookery_tokens::Cor;
use rookery_ui::{Acervo, Quadro, tinta};

pub(crate) const CORES: [Cor; 6] = [
    Cor::hex(0x3A5F8A),
    Cor::hex(0x8A5A3A),
    Cor::hex(0x4F7A4A),
    Cor::hex(0xB08A3C),
    Cor::hex(0x6A4A7A),
    Cor::hex(0x2F6F73),
];
const CEU: [Cor; 6] = [
    Cor::hex(0x9CC4E4),
    Cor::hex(0xE8C9A8),
    Cor::hex(0xBFD8B4),
    Cor::hex(0xF0DDA0),
    Cor::hex(0xD3BEDD),
    Cor::hex(0xA9D3D2),
];
const NOMES: [&str; 6] = [
    "gralha-azul.png",
    "tuiuiu-no-ninho.png",
    "araucaria.png",
    "bem-te-vi.png",
    "beija-flor.png",
    "martim-pescador.png",
];
const PROPORCOES: [f32; 6] = [0.75, 1.2, 1.0, 0.66, 1.3, 0.8];
const LADO: u32 = 192;

fn no_morro(x: f32, y: f32, qual: usize) -> bool {
    let pico = 0.3 + 0.12 * (qual % 4) as f32;
    let altura = 0.75 - 0.45 * (1.0 - (x - pico).abs() * 2.2).max(0.0);
    y > altura
}

fn no_sol(x: f32, y: f32, qual: usize) -> bool {
    let meio = 0.78 - 0.1 * (qual % 3) as f32;
    (x - meio).hypot(y - 0.24) < 0.1
}

fn cor_em(x: f32, y: f32, qual: usize) -> Cor {
    if no_morro(x, y, qual) {
        CORES[qual % CORES.len()]
    } else if no_sol(x, y, qual) {
        CORES[(qual + 3) % CORES.len()]
    } else {
        CEU[qual % CEU.len()]
    }
}

pub(crate) fn paisagem(qual: usize, largura: u32, altura: u32) -> RgbImage {
    RgbImage::from_fn(largura, altura, |x, y| {
        let lugar = |posicao: u32, total: u32| posicao as f32 / total as f32;
        let [vermelho, verde, azul, _] = cor_em(lugar(x, largura), lugar(y, altura), qual)
            .rgba()
            .to_be_bytes();
        Rgb([vermelho, verde, azul])
    })
}

fn em_png(qual: usize) -> Option<Vec<u8>> {
    let altura = (LADO as f32 * PROPORCOES[qual % PROPORCOES.len()]) as u32;
    let mut dados = Cursor::new(Vec::new());
    paisagem(qual, LADO, altura)
        .write_to(&mut dados, ImageFormat::Png)
        .ok()?;
    Some(dados.into_inner())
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

impl Acervo for Aves {
    fn total(&self) -> usize {
        self.numeros.len()
    }

    fn quadro(&self, indice: usize) -> Quadro {
        let numero = self.numeros[indice];
        Quadro {
            largura: 1.0,
            altura: PROPORCOES[numero % PROPORCOES.len()],
            cor: CORES[numero % CORES.len()],
        }
    }

    fn miniatura(&self, indice: usize) -> Option<Vec<u8>> {
        em_png(self.numeros[indice])
    }

    fn nome(&self, indice: usize) -> String {
        NOMES[self.numeros[indice] % NOMES.len()].to_owned()
    }

    fn formato(&self, _indice: usize) -> String {
        "PNG".to_owned()
    }
}

#[derive(IntoElement)]
pub(super) struct Paisagem {
    qual: usize,
    altura: f32,
}

impl Paisagem {
    pub fn nova(qual: usize, altura: f32) -> Self {
        Self { qual, altura }
    }
}

impl RenderOnce for Paisagem {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        let qual = self.qual;
        canvas(
            |_, _, _| (),
            move |area, (), janela, _| {
                let passo = 4.0;
                let quantas = |lado| (f32::from(lado) / passo).ceil() as usize;
                let (colunas, linhas) = (quantas(area.size.width), quantas(area.size.height));
                for linha in 0..linhas {
                    for coluna in 0..colunas {
                        let lugar =
                            |posicao: usize, total: usize| (posicao as f32 + 0.5) / total as f32;
                        let cor = cor_em(lugar(coluna, colunas), lugar(linha, linhas), qual);
                        let canto = point(px(coluna as f32 * passo), px(linha as f32 * passo));
                        let celula =
                            gpui::Bounds::new(area.origin + canto, size(px(passo), px(passo)));
                        janela.paint_quad(fill(celula.intersect(&area), tinta(cor)));
                    }
                }
            },
        )
        .w_full()
        .h(px(self.altura))
    }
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
    pub cor: Cor,
    pub olho: Cor,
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
                        janela.paint_quad(fill(bloco, tinta(cor)));
                    }
                }
            },
        )
        .size(px(lado * PASSARO.len() as f32))
    }
}
