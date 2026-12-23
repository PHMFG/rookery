use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use gif::{DisposalMethod, Encoder, Frame};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{RgbImage, Rgba, RgbaImage, imageops};

const IGUAL_AO_DE_ANTES: Rgba<u8> = Rgba([0, 0, 0, 0]);
const MAIS_FIEL: i32 = 1;
const QUALIDADE: u8 = 90;
const VEZES_MENOR: usize = 2;
const CENTESIMOS_EM_TRES_BATIDAS: usize = 10;

fn criar(arquivo: &Path) -> BufWriter<File> {
    BufWriter::new(File::create(arquivo).expect("a pasta das imagens aceita escrita"))
}

pub(crate) fn em_imagem(imagem: &RgbaImage, pasta: &Path, nome: &str) {
    let imagem = image::DynamicImage::ImageRgba8(imagem.clone()).into_rgb8();
    let (png, jpg) = (em_png(&imagem), em_jpg(&imagem));
    let (dados, fim, outro) = if jpg.len() * VEZES_MENOR < png.len() {
        (jpg, "jpg", "png")
    } else {
        (png, "png", "jpg")
    };
    let _nao_existia = fs::remove_file(pasta.join(format!("{nome}.{outro}")));
    fs::write(pasta.join(format!("{nome}.{fim}")), dados)
        .expect("a pasta das imagens aceita escrita");
}

fn em_png(imagem: &RgbImage) -> Vec<u8> {
    let mut dados = Vec::new();
    let gravador =
        PngEncoder::new_with_quality(&mut dados, CompressionType::Best, FilterType::Adaptive);
    imagem
        .write_with_encoder(gravador)
        .expect("a imagem cabe em PNG");
    dados
}

fn em_jpg(imagem: &RgbImage) -> Vec<u8> {
    let mut dados = Vec::new();
    imagem
        .write_with_encoder(JpegEncoder::new_with_quality(&mut dados, QUALIDADE))
        .expect("a imagem cabe em JPEG");
    dados
}

pub(crate) fn em_gif(quadros: &[RgbaImage], arquivo: &Path) {
    let (largura, altura) = quadros[0].dimensions();
    let (largura, altura) = (largura as u16, altura as u16);
    let mut gravador = Encoder::new(criar(arquivo), largura, altura, &[])
        .expect("a pasta das imagens aceita escrita");
    let mut antes = None;
    for iguais in quadros.chunk_by(|um, outro| um == outro) {
        let quadro = &iguais[0];
        let novo = antes.map_or_else(|| quadro.clone(), |antes| so_o_que_mudou(antes, quadro));
        let quadro_do_gif = Frame {
            delay: (iguais.len() * CENTESIMOS_EM_TRES_BATIDAS / 3) as u16,
            dispose: DisposalMethod::Keep,
            ..Frame::from_rgba_speed(largura, altura, &mut novo.into_raw(), MAIS_FIEL)
        };
        gravador
            .write_frame(&quadro_do_gif)
            .expect("o quadro cabe em GIF");
        antes = Some(quadro);
    }
}

fn so_o_que_mudou(antes: &RgbaImage, agora: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(agora.width(), agora.height(), |x, y| {
        let ponto = agora.get_pixel(x, y);
        if antes.get_pixel(x, y) == ponto {
            IGUAL_AO_DE_ANTES
        } else {
            *ponto
        }
    })
}

pub(crate) fn sem_sobra_embaixo(imagem: &RgbaImage, margem: u32) -> RgbaImage {
    let fundo = imagem.get_pixel(0, imagem.height() - 1);
    let ultima = imagem
        .rows()
        .rposition(|linha| linha.into_iter().any(|ponto| ponto != fundo))
        .unwrap_or_default() as u32;
    let altura = (ultima + 1 + margem).min(imagem.height());
    imageops::crop_imm(imagem, 0, 0, imagem.width(), altura).to_image()
}
