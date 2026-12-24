use std::fmt;
use std::path::Path;
use std::time::Duration;

use image::imageops;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits, RgbaImage};

use crate::{color, dimensions, gltf};

const MEMORIA_AO_ABRIR: u64 = 512 * 1024 * 1024;
const PRAZO: Duration = Duration::from_secs(20);
const ABERTAS_AQUI: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];
const DESENHADAS_AQUI: [&str; 2] = ["glb", "gltf"];
const IMAGENS_DO_SISTEMA: [&str; 17] = [
    "avif", "heic", "heif", "tif", "tiff", "bmp", "svg", "ico", "icns", "psd", "jxl", "raw", "dng",
    "cr2", "cr3", "nef", "arw",
];
const VIDEOS_DO_SISTEMA: [&str; 3] = ["mp4", "mov", "m4v"];
const OUTROS_DO_SISTEMA: [&str; 17] = [
    "pdf", "ttf", "otf", "ttc", "obj", "stl", "usdz", "usd", "usdc", "ply", "docx", "xlsx", "pptx",
    "pages", "numbers", "key", "rtf",
];
const QUASE_NADA: u8 = 8;
const DIFERENCA_ACEITA: f64 = 0.03;

#[derive(Debug)]
pub struct Desenho {
    pub imagem: DynamicImage,
    pub largura: u32,
    pub altura: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    SemPrevia,
    Danificado(String),
}

impl fmt::Display for Falha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SemPrevia => write!(f, "este tipo de arquivo não tem prévia"),
            Self::Danificado(causa) => write!(f, "o arquivo não pôde ser lido: {causa}"),
        }
    }
}

impl std::error::Error for Falha {}

pub fn abrir(caminho: &Path, lado: u32) -> Result<Desenho, Falha> {
    rookery_report::tentar(|| escolher(caminho, lado))
        .unwrap_or_else(|| Err(Falha::Danificado("o leitor de imagens falhou".to_owned())))
}

fn escolher(caminho: &Path, lado: u32) -> Result<Desenho, Falha> {
    let tipo = caminho
        .extension()
        .map(|tipo| tipo.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let tipo = tipo.as_str();
    if DESENHADAS_AQUI.contains(&tipo) {
        return gltf::ler(caminho)
            .and_then(|malha| malha.desenhar(lado))
            .map(|imagem| Desenho::do_tamanho(imagem.into()))
            .ok_or(Falha::SemPrevia);
    }
    if IMAGENS_DO_SISTEMA.contains(&tipo) {
        return pelo_sistema(caminho, lado)
            .map(|desenho| desenho.com_medida(dimensions::da_imagem(caminho)));
    }
    if VIDEOS_DO_SISTEMA.contains(&tipo) {
        return pelo_sistema(caminho, lado)
            .map(|desenho| desenho.com_medida(dimensions::do_video(caminho)));
    }
    if OUTROS_DO_SISTEMA.contains(&tipo) {
        return pelo_sistema(caminho, lado).map(Desenho::sem_margem);
    }
    match aqui_mesmo(caminho) {
        Ok(imagem) => Ok(Desenho::do_tamanho(imagem)),
        Err(ImageError::Limits(_)) => Err(Falha::SemPrevia),
        Err(causa) if ABERTAS_AQUI.contains(&tipo) => Err(Falha::Danificado(causa.to_string())),
        Err(_) => Err(Falha::SemPrevia),
    }
}

fn aqui_mesmo(caminho: &Path) -> Result<DynamicImage, ImageError> {
    let mut leitor = ImageReader::open(caminho)?.with_guessed_format()?;
    let mut limites = Limits::default();
    limites.max_alloc = Some(MEMORIA_AO_ABRIR);
    leitor.limits(limites);
    let mut decodificador = leitor.into_decoder()?;
    let rotacao = decodificador.orientation()?;
    let perfil = decodificador.icc_profile().ok().flatten();
    let mut imagem = DynamicImage::from_decoder(decodificador)?;
    if let Some(perfil) = perfil {
        color::passar_para_srgb(&mut imagem, &perfil);
    }
    imagem.apply_orientation(rotacao);
    Ok(imagem)
}

fn pelo_sistema(caminho: &Path, lado: u32) -> Result<Desenho, Falha> {
    let pintura = rookery_macos::pintar(caminho, lado, PRAZO).map_err(|_| Falha::SemPrevia)?;
    RgbaImage::from_raw(pintura.largura, pintura.altura, pintura.rgba)
        .map(|imagem| Desenho::do_tamanho(imagem.into()))
        .ok_or(Falha::SemPrevia)
}

impl Desenho {
    fn do_tamanho(imagem: DynamicImage) -> Self {
        Self {
            largura: imagem.width(),
            altura: imagem.height(),
            imagem,
        }
    }

    fn com_medida(self, medida: Option<(u32, u32)>) -> Self {
        let (vista_largura, vista_altura) = (self.imagem.width(), self.imagem.height());
        let combina = |(largura, altura): &(u32, u32)| {
            let uma = f64::from(*largura) * f64::from(vista_altura);
            let outra = f64::from(*altura) * f64::from(vista_largura);
            (uma - outra).abs() <= uma.max(outra) * DIFERENCA_ACEITA
        };
        let certa = medida.and_then(|(largura, altura)| {
            [(largura, altura), (altura, largura)]
                .into_iter()
                .find(combina)
        });
        match certa {
            Some((largura, altura)) => Self {
                largura,
                altura,
                ..self
            },
            None => self,
        }
    }

    fn sem_margem(self) -> Self {
        if !self.imagem.color().has_alpha() {
            return self;
        }
        let imagem = self.imagem.to_rgba8();
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, ponto) in imagem.enumerate_pixels() {
            if ponto.0[3] > QUASE_NADA {
                (x0, y0) = (x0.min(x), y0.min(y));
                (x1, y1) = (x1.max(x), y1.max(y));
            }
        }
        if x0 > x1 {
            return self;
        }
        let recorte = imageops::crop_imm(&imagem, x0, y0, x1 - x0 + 1, y1 - y0 + 1);
        Self::do_tamanho(recorte.to_image().into())
    }
}
