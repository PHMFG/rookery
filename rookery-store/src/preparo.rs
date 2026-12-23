use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits};

use crate::cores::{self, Tom};
use crate::{Erro, Impressao, Situacao, Tipo, original};

pub const LADO_DA_MINIATURA: u32 = 256;
const QUALIDADE: u8 = 82;
const MEMORIA_AO_ABRIR: u64 = 512 * 1024 * 1024;
const FORMATOS_COM_PREVIA: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];

#[derive(Debug)]
pub struct Preparado {
    pub(crate) impressao: Impressao,
    pub(crate) extensao: String,
    pub(crate) bytes: u64,
    pub(crate) nome: String,
    pub(crate) previa: Previa,
    pub(crate) na_biblioteca: bool,
}

#[derive(Debug)]
pub(crate) enum Previa {
    Pronta(Miniatura),
    Nenhuma,
    Danificada,
}

#[derive(Debug)]
pub(crate) struct Miniatura {
    pub largura: u32,
    pub altura: u32,
    pub cor: u32,
    pub tons: Vec<Tom>,
    pub dados: Vec<u8>,
}

impl Preparado {
    pub const fn tem_miniatura(&self) -> bool {
        matches!(self.previa, Previa::Pronta(_))
    }

    pub(crate) fn tipo(&self) -> Tipo {
        match Tipo::da_extensao(&self.extensao) {
            Tipo::Outro if self.tem_miniatura() => Tipo::Imagem,
            tipo => tipo,
        }
    }
}

impl Previa {
    pub const fn situacao(&self) -> Situacao {
        match self {
            Self::Pronta(_) => Situacao::Inteiro,
            Self::Nenhuma => Situacao::SemPrevia,
            Self::Danificada => Situacao::Danificado,
        }
    }

    pub const fn miniatura(&self) -> Option<&Miniatura> {
        match self {
            Self::Pronta(miniatura) => Some(miniatura),
            Self::Nenhuma | Self::Danificada => None,
        }
    }
}

pub(crate) fn preparar(pasta: &Path, origem: &Path) -> Result<Preparado, Erro> {
    let copia = original::copiar(pasta, origem)?;
    Ok(Preparado {
        previa: previa(&copia.caminho),
        impressao: copia.impressao,
        extensao: copia.extensao,
        bytes: copia.bytes,
        nome: nome(origem),
        na_biblioteca: true,
    })
}

pub(crate) fn preparar_sem_gravar(origem: &Path) -> Result<Preparado, Erro> {
    let (impressao, bytes) = original::calcular(origem)?;
    Ok(Preparado {
        previa: previa(origem),
        impressao,
        extensao: original::extensao(origem),
        bytes,
        nome: nome(origem),
        na_biblioteca: false,
    })
}

pub(crate) fn previa(caminho: &Path) -> Previa {
    match rookery_report::tentar(|| miniatura(caminho)) {
        Some(Ok(miniatura)) => Previa::Pronta(miniatura),
        Some(Err(ImageError::Limits(_))) => Previa::Nenhuma,
        _ if FORMATOS_COM_PREVIA.contains(&original::extensao(caminho).as_str()) => {
            Previa::Danificada
        }
        _ => Previa::Nenhuma,
    }
}

fn nome(origem: &Path) -> String {
    origem
        .file_name()
        .map(|nome| nome.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn miniatura(caminho: &Path) -> Result<Miniatura, ImageError> {
    let mut leitor = ImageReader::open(caminho)?.with_guessed_format()?;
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
    Ok(Miniatura {
        largura,
        altura,
        cor: cor_media(&reduzida),
        tons: cores::principais(&reduzida),
        dados: comprimir(&reduzida)?,
    })
}

fn abrir_em_pe(leitor: ImageReader<BufReader<File>>) -> Result<DynamicImage, ImageError> {
    let mut decodificador = leitor.into_decoder()?;
    let rotacao = decodificador.orientation()?;
    let mut imagem = DynamicImage::from_decoder(decodificador)?;
    imagem.apply_orientation(rotacao);
    Ok(imagem)
}

fn comprimir(imagem: &DynamicImage) -> Result<Vec<u8>, ImageError> {
    let mut dados = Cursor::new(Vec::new());
    if imagem.color().has_alpha() {
        imagem
            .to_rgba8()
            .write_with_encoder(PngEncoder::new(&mut dados))?;
    } else {
        imagem
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut dados, QUALIDADE))?;
    }
    Ok(dados.into_inner())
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
    empacotar(soma.map(|canal| (canal / total.max(1)) as u8))
}

pub(crate) const fn empacotar([vermelho, verde, azul]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, vermelho, verde, azul])
}

pub(crate) const fn separar(cor: u32) -> [u8; 3] {
    let [_, vermelho, verde, azul] = cor.to_be_bytes();
    [vermelho, verde, azul]
}
