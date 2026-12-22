use std::fs::File;
use std::io::{BufReader, Cursor};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};

use crate::{Erro, Impressao, original};

pub const LADO_DA_MINIATURA: u32 = 256;
const QUALIDADE: u8 = 82;
const MEMORIA_AO_ABRIR: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub struct Preparado {
    pub(crate) impressao: Impressao,
    pub(crate) extensao: String,
    pub(crate) bytes: u64,
    pub(crate) nome: String,
    pub(crate) imagem: Option<Miniatura>,
}

#[derive(Debug)]
pub(crate) struct Miniatura {
    pub largura: u32,
    pub altura: u32,
    pub cor: u32,
    pub dados: Vec<u8>,
}

impl Preparado {
    pub fn tem_miniatura(&self) -> bool {
        self.imagem.is_some()
    }
}

pub(crate) fn preparar(pasta: &Path, origem: &Path) -> Result<Preparado, Erro> {
    let copia = original::copiar(pasta, origem)?;
    let guardado = original::caminho(pasta, copia.impressao, &copia.extensao);
    Ok(Preparado {
        impressao: copia.impressao,
        extensao: copia.extensao,
        bytes: copia.bytes,
        nome: nome(origem),
        imagem: miniatura_sem_derrubar(&guardado),
    })
}

fn nome(origem: &Path) -> String {
    origem
        .file_name()
        .map(|nome| nome.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn miniatura_sem_derrubar(caminho: &Path) -> Option<Miniatura> {
    catch_unwind(AssertUnwindSafe(|| miniatura(caminho)))
        .ok()
        .flatten()
}

fn miniatura(caminho: &Path) -> Option<Miniatura> {
    let mut leitor = ImageReader::open(caminho)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limites = Limits::default();
    limites.max_alloc = Some(MEMORIA_AO_ABRIR);
    leitor.limits(limites);
    let imagem = abrir_em_pe(leitor)?;
    let (largura, altura) = (imagem.width(), imagem.height());
    let reduzida = if largura.max(altura) > LADO_DA_MINIATURA {
        imagem.resize(LADO_DA_MINIATURA, LADO_DA_MINIATURA, FilterType::Triangle)
    } else {
        imagem
    };
    Some(Miniatura {
        largura,
        altura,
        cor: cor_media(&reduzida),
        dados: comprimir(&reduzida)?,
    })
}

fn abrir_em_pe(leitor: ImageReader<BufReader<File>>) -> Option<DynamicImage> {
    let mut decodificador = leitor.into_decoder().ok()?;
    let rotacao = decodificador.orientation().ok()?;
    let mut imagem = DynamicImage::from_decoder(decodificador).ok()?;
    imagem.apply_orientation(rotacao);
    Some(imagem)
}

fn comprimir(imagem: &DynamicImage) -> Option<Vec<u8>> {
    let mut dados = Cursor::new(Vec::new());
    if imagem.color().has_alpha() {
        imagem
            .to_rgba8()
            .write_with_encoder(PngEncoder::new(&mut dados))
            .ok()?;
    } else {
        imagem
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut dados, QUALIDADE))
            .ok()?;
    }
    Some(dados.into_inner())
}

fn cor_media(imagem: &DynamicImage) -> u32 {
    let imagem = imagem.to_rgb8();
    let total = u64::from(imagem.width()) * u64::from(imagem.height());
    let soma = imagem.pixels().fold([0_u64; 3], |mut soma, ponto| {
        for (canal, valor) in soma.iter_mut().zip(ponto.0) {
            *canal += u64::from(valor);
        }
        soma
    });
    let [vermelho, verde, azul] = soma.map(|canal| (canal / total.max(1)) as u8);
    u32::from_be_bytes([0, vermelho, verde, azul])
}
