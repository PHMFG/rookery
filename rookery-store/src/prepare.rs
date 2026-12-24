use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageError};
use rookery_preview::Desenho;

use crate::colors::{self, Tom};
use crate::signature::Assinatura;
use crate::{Erro, Impressao, Situacao, Tipo, original};

pub const LADO_DA_MINIATURA: u32 = 256;
const LADO_DO_DESENHO: u32 = 1024;
const QUALIDADE: u8 = 82;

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
    Pronta(Box<Miniatura>),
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
    pub assinatura: Assinatura,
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
    let desenho = match rookery_preview::abrir(caminho, LADO_DO_DESENHO) {
        Ok(desenho) => desenho,
        Err(rookery_preview::Falha::SemPrevia) => return Previa::Nenhuma,
        Err(rookery_preview::Falha::Danificado(_)) => return Previa::Danificada,
    };
    miniatura(&desenho).map_or(Previa::Danificada, |pronta| {
        Previa::Pronta(Box::new(pronta))
    })
}

fn nome(origem: &Path) -> String {
    origem
        .file_name()
        .map(|nome| nome.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn miniatura(desenho: &Desenho) -> Result<Miniatura, ImageError> {
    let imagem = &desenho.imagem;
    let maior = imagem.width().max(imagem.height());
    let reduzida = if maior > LADO_DA_MINIATURA {
        &imagem.resize(LADO_DA_MINIATURA, LADO_DA_MINIATURA, FilterType::Triangle)
    } else {
        imagem
    };
    Ok(Miniatura {
        largura: desenho.largura,
        altura: desenho.altura,
        cor: cor_media(reduzida),
        tons: colors::principais(reduzida),
        dados: comprimir(reduzida)?,
        assinatura: Assinatura::da_imagem(reduzida),
    })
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
    let imagem = imagem.to_rgba8();
    let (mut soma, mut total) = ([0_u64; 3], 0);
    for ponto in imagem.pixels() {
        let [vermelho, verde, azul, opacidade] = ponto.0.map(u64::from);
        for (canal, valor) in soma.iter_mut().zip([vermelho, verde, azul]) {
            *canal += valor * opacidade;
        }
        total += opacidade;
    }
    empacotar(soma.map(|canal| (canal / total.max(1)) as u8))
}

pub(crate) const fn empacotar([vermelho, verde, azul]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, vermelho, verde, azul])
}

pub(crate) const fn separar(cor: u32) -> [u8; 3] {
    let [_, vermelho, verde, azul] = cor.to_be_bytes();
    [vermelho, verde, azul]
}
