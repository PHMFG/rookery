use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{
    DynamicImage, GrayImage, ImageBuffer, ImageDecoder, ImageEncoder, ImageReader, Luma, Rgb,
    RgbImage, Rgba, RgbaImage,
};
use rookery_preview::abrir;
use tempfile::TempDir;

const LADO: u32 = 256;
const FAIXA: u32 = 64;
const PURAS: [Par; 4] = [
    Par {
        em_p3: [234, 51, 35],
        em_srgb: [255, 0, 0],
    },
    Par {
        em_p3: [117, 251, 76],
        em_srgb: [0, 255, 0],
    },
    Par {
        em_p3: [0, 0, 245],
        em_srgb: [0, 0, 255],
    },
    Par {
        em_p3: [128, 128, 128],
        em_srgb: [128, 128, 128],
    },
];
const DE_FOTO: [Par; 4] = [
    Par {
        em_p3: [210, 160, 130],
        em_srgb: [219, 157, 125],
    },
    Par {
        em_p3: [100, 150, 220],
        em_srgb: [83, 152, 226],
    },
    Par {
        em_p3: [70, 110, 50],
        em_srgb: [56, 111, 41],
    },
    Par {
        em_p3: [128, 128, 128],
        em_srgb: [128, 128, 128],
    },
];
const PERFIS_DO_MACOS: &str = "/System/Library/ColorSync/Profiles";

struct Par {
    em_p3: [u8; 3],
    em_srgb: [u8; 3],
}

fn pasta() -> TempDir {
    tempfile::tempdir().expect("a pasta temporária abre")
}

fn perfil(nome: &str) -> Vec<u8> {
    fs::read(Path::new(PERFIS_DO_MACOS).join(nome)).expect("o macOS traz os perfis comuns")
}

fn display_p3() -> Vec<u8> {
    perfil("Display P3.icc")
}

fn escrever<'a, C: ImageEncoder>(
    imagem: &DynamicImage,
    perfil: Option<&[u8]>,
    gravador: impl FnOnce(Cursor<&'a mut Vec<u8>>) -> C,
    dados: &'a mut Vec<u8>,
) {
    let mut gravador = gravador(Cursor::new(dados));
    if let Some(perfil) = perfil {
        gravador
            .set_icc_profile(perfil.to_vec())
            .expect("o formato aceita perfil");
    }
    imagem
        .write_with_encoder(gravador)
        .expect("a imagem de teste é escrita");
}

fn gravar(
    pasta: &Path,
    nome: &str,
    imagem: impl Into<DynamicImage>,
    perfil: Option<&[u8]>,
) -> PathBuf {
    let (caminho, imagem) = (pasta.join(nome), imagem.into());
    let mut dados = Vec::new();
    match caminho.extension().and_then(|tipo| tipo.to_str()) {
        Some("jpg") => escrever(
            &imagem,
            perfil,
            |saida| JpegEncoder::new_with_quality(saida, 100),
            &mut dados,
        ),
        Some("webp") => escrever(&imagem, perfil, WebPEncoder::new_lossless, &mut dados),
        _ => escrever(&imagem, perfil, PngEncoder::new, &mut dados),
    }
    fs::write(&caminho, dados).expect("o arquivo de teste é gravado");
    caminho
}

fn converter_com_o_macos(origem: &Path, tipo: &str) -> PathBuf {
    let destino = origem.with_extension(tipo);
    let saida = Command::new("/usr/bin/sips")
        .args(["-s", "format", tipo, "-s", "formatOptions", "100"])
        .arg(origem)
        .arg("--out")
        .arg(&destino)
        .output()
        .expect("o macOS traz o sips");
    assert!(saida.status.success(), "{saida:?}");
    destino
}

fn cor_do_meio(caminho: &Path) -> [u8; 4] {
    let imagem = abrir(caminho, LADO).expect("a imagem abre").imagem;
    imagem
        .to_rgba8()
        .get_pixel(imagem.width() / 2, imagem.height() / 2)
        .0
}

fn perto(cor: [u8; 3], certa: [u8; 3], folga: u8) -> bool {
    cor.iter()
        .zip(certa)
        .all(|(canal, certo)| canal.abs_diff(certo) <= folga)
}

fn conferir(caminho: &Path, certa: [u8; 3], folga: u8) {
    let [cor @ .., opacidade] = cor_do_meio(caminho);
    assert!(
        perto(cor, certa, folga) && opacidade == u8::MAX,
        "{}: saiu {cor:?}, o certo é {certa:?}",
        caminho.display()
    );
}

fn todas_as_cores() -> RgbImage {
    RgbImage::from_fn(64, 64, |x, y| {
        Rgb([x * 4, y * 4, (x + y) * 2].map(|canal| canal as u8))
    })
}

#[test]
fn foto_em_display_p3_aparece_com_a_cor_certa_em_srgb() {
    let pasta = pasta();
    let perfil = display_p3();
    for Par { em_p3, em_srgb } in PURAS.into_iter().chain(DE_FOTO) {
        let foto = RgbImage::from_pixel(320, 240, Rgb(em_p3));
        for nome in ["foto.jpg", "foto.png", "foto.webp"] {
            let caminho = gravar(pasta.path(), nome, foto.clone(), Some(&perfil));
            conferir(&caminho, em_srgb, 3);
        }
    }
}

#[test]
fn foto_que_o_macos_desenha_nao_escurece_por_ter_uma_cor_viva() {
    let pasta = pasta();
    let pares: Vec<Par> = PURAS.into_iter().chain(DE_FOTO).collect();
    let largura = FAIXA * u32::try_from(pares.len()).expect("são poucas cores");
    let faixas = RgbImage::from_fn(
        largura,
        FAIXA,
        |x, _| Rgb(pares[(x / FAIXA) as usize].em_p3),
    );
    let png = gravar(pasta.path(), "faixas.png", faixas, Some(&display_p3()));
    for tipo in ["heic", "tiff"] {
        let desenho = abrir(&converter_com_o_macos(&png, tipo), 1024).expect("a imagem abre");
        let imagem = desenho.imagem.into_rgb8();
        assert_eq!(imagem.dimensions(), (largura, FAIXA));
        for (meio, par) in (FAIXA / 2..).step_by(FAIXA as usize).zip(&pares) {
            let Rgb(saiu) = *imagem.get_pixel(meio, FAIXA / 2);
            assert!(
                perto(saiu, par.em_srgb, 3),
                "{tipo}: saiu {saiu:?}, o certo é {:?}",
                par.em_srgb
            );
        }
    }
}

#[test]
fn a_transparencia_e_os_16_bits_sobrevivem_a_conversao() {
    let pasta = pasta();
    let perfil = display_p3();
    let vermelho = Rgba([234, 51, 35, 90]);
    let caminho = gravar(
        pasta.path(),
        "vidro.png",
        RgbaImage::from_pixel(8, 8, vermelho),
        Some(&perfil),
    );
    let [canal, .., opacidade] = cor_do_meio(&caminho);
    assert!(canal >= 252 && opacidade == 90, "{canal} {opacidade}");

    let fundo: ImageBuffer<Rgb<u16>, Vec<u16>> =
        ImageBuffer::from_pixel(8, 8, Rgb([234, 51, 35].map(|canal| canal * 257)));
    let caminho = gravar(pasta.path(), "fundo.png", fundo, Some(&perfil));
    conferir(&caminho, [255, 0, 0], 3);
    let desenho = abrir(&caminho, LADO).expect("a imagem abre");
    assert_eq!(desenho.imagem.color(), image::ColorType::Rgb16);
}

#[test]
fn foto_em_cinza_segue_o_perfil_de_cinza() {
    let pasta = pasta();
    let cinza = perfil("Generic Gray Profile.icc");
    let foto = GrayImage::from_pixel(8, 8, Luma([128]));
    let caminho = gravar(pasta.path(), "cinza.png", foto, Some(&cinza));
    conferir(&caminho, [146, 146, 146], 2);
}

#[test]
fn imagem_em_srgb_ou_sem_perfil_sai_ponto_por_ponto_igual() {
    let pasta = pasta();
    for perfil in [None, Some(perfil("sRGB Profile.icc"))] {
        let caminho = gravar(
            pasta.path(),
            "foto.png",
            todas_as_cores(),
            perfil.as_deref(),
        );
        let desenho = abrir(&caminho, LADO).expect("a imagem abre");
        assert_eq!(desenho.imagem.into_rgb8(), todas_as_cores());
    }
}

#[test]
fn perfil_que_nao_serve_para_a_imagem_e_deixado_de_lado() {
    let pasta = pasta();
    let texto = b"isto nao descreve cor nenhuma".to_vec();
    for perfil in [
        perfil("Generic CMYK Profile.icc"),
        perfil("Generic Gray Profile.icc"),
        perfil("Generic Lab Profile.icc"),
        texto,
        Vec::new(),
    ] {
        for nome in ["foto.png", "foto.webp"] {
            let caminho = gravar(pasta.path(), nome, todas_as_cores(), Some(&perfil));
            let desenho = abrir(&caminho, LADO).expect("a imagem abre");
            assert_eq!(desenho.imagem.into_rgb8(), todas_as_cores(), "{nome}");
        }
    }
}

#[test]
fn perfil_estragado_nao_impede_de_abrir_a_imagem() {
    let pasta = pasta();
    let foto = RgbImage::from_pixel(4, 4, Rgb([234, 51, 35]));
    let provisorio = pasta.path().join("do-macos.png");
    let heic = converter_com_o_macos(
        &gravar(pasta.path(), "foto.png", foto.clone(), Some(&display_p3())),
        "heic",
    );
    rookery_macos::desenhar(&heic, &provisorio, LADO, std::time::Duration::from_secs(20))
        .expect("o macOS desenha a foto");
    let de_tabelas = ImageReader::open(&provisorio)
        .expect("o arquivo do macOS existe")
        .into_decoder()
        .and_then(|mut leitor| leitor.icc_profile())
        .expect("o arquivo do macOS abre")
        .expect("o macOS diz o perfil de uma foto em Display P3");
    for inteiro in [display_p3(), de_tabelas] {
        let passo = inteiro.len().div_ceil(50);
        for lugar in (0..inteiro.len()).step_by(passo) {
            let mut trocado = inteiro.clone();
            trocado[lugar] ^= 0xFF;
            for perfil in [&trocado, &inteiro[..lugar].to_vec()] {
                let caminho = gravar(pasta.path(), "estragada.png", foto.clone(), Some(perfil));
                assert!(abrir(&caminho, LADO).is_ok(), "byte {lugar}");
            }
        }
    }
}
