use std::cell::RefCell;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use gpui::{Bounds, Pixels, RenderImage, size};
use image::{ColorType, DynamicImage, Frame, ImageDecoder, ImageReader, RgbaImage};

const LADO: u32 = 256;
const BYTES_NA_PLACA: usize = 4;

thread_local! {
    static RASCUNHO: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone)]
pub(crate) struct Miniatura {
    pub placa: Arc<RenderImage>,
    largura: f32,
    altura: f32,
}

impl Miniatura {
    pub fn placa_em(&self, lugar: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            lugar.origin,
            size(
                lugar.size.width / self.largura,
                lugar.size.height / self.altura,
            ),
        )
    }
}

pub(crate) fn abrir(dados: &[u8]) -> Option<Miniatura> {
    catch_unwind(AssertUnwindSafe(|| decodificar(dados)))
        .ok()
        .flatten()
}

fn decodificar(dados: &[u8]) -> Option<Miniatura> {
    let decodificador = ImageReader::new(Cursor::new(dados))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let (largura, altura) = decodificador.dimensions();
    let bytes_por_ponto = match decodificador.color_type() {
        ColorType::Rgb8 if largura.max(altura) <= LADO => 3,
        ColorType::Rgba8 if largura.max(altura) <= LADO => 4,
        _ => return reduzir(decodificador),
    };
    RASCUNHO.with_borrow_mut(|rascunho| {
        rascunho.resize(decodificador.total_bytes() as usize, 0);
        decodificador.read_image(rascunho).ok()?;
        em_placa(rascunho, bytes_por_ponto, largura, altura)
    })
}

fn reduzir(decodificador: impl ImageDecoder) -> Option<Miniatura> {
    let pontos = DynamicImage::from_decoder(decodificador)
        .ok()?
        .thumbnail(LADO, LADO)
        .into_rgba8();
    em_placa(pontos.as_raw(), 4, pontos.width(), pontos.height())
}

fn em_placa(pontos: &[u8], bytes_por_ponto: usize, largura: u32, altura: u32) -> Option<Miniatura> {
    let bytes_da_linha = largura as usize * bytes_por_ponto;
    if bytes_da_linha == 0 || altura == 0 {
        return None;
    }
    let mut placa = RgbaImage::new(LADO, LADO);
    let (linhas, _) = placa.as_chunks_mut::<{ LADO as usize * BYTES_NA_PLACA }>();
    for (numero, linha) in linhas.iter_mut().enumerate() {
        let origem = numero.min(altura as usize - 1) * bytes_da_linha;
        copiar_linha(
            &pontos[origem..origem + bytes_da_linha],
            bytes_por_ponto,
            linha,
        );
    }
    let fracao = |medida: u32| medida as f32 / LADO as f32;
    Some(Miniatura {
        largura: fracao(largura),
        altura: fracao(altura),
        placa: Arc::new(RenderImage::new(vec![Frame::new(placa)])),
    })
}

fn copiar_linha(origem: &[u8], bytes_por_ponto: usize, destino: &mut [u8]) {
    let pontos = origem.chunks_exact(bytes_por_ponto);
    let com_borda = pontos.clone().chain(pontos.last());
    let (lugares, _) = destino.as_chunks_mut::<BYTES_NA_PLACA>();
    for (ponto, lugar) in com_borda.zip(lugares) {
        let opacidade = ponto.get(3).copied().unwrap_or(u8::MAX);
        *lugar = [ponto[2], ponto[1], ponto[0], opacidade];
    }
}

#[cfg(test)]
mod testes {
    use gpui::{point, px};
    use image::{ImageFormat, Rgb, RgbImage};

    use super::*;

    fn png(largura: u32, altura: u32) -> Vec<u8> {
        let mut dados = Cursor::new(Vec::new());
        RgbImage::from_pixel(largura, altura, Rgb([10, 20, 30]))
            .write_to(&mut dados, ImageFormat::Png)
            .unwrap();
        dados.into_inner()
    }

    #[test]
    fn dados_danificados_nao_derrubam_o_app() {
        assert!(abrir(b"isto nao e uma imagem").is_none());
    }

    #[test]
    fn toda_miniatura_ocupa_a_mesma_placa() {
        for (largura, altura) in [(256, 100), (30, 256), (1000, 400)] {
            let miniatura = abrir(&png(largura, altura)).unwrap();
            let medida = miniatura.placa.size(0);
            assert_eq!((medida.width.0, medida.height.0), (256, 256));
        }
    }

    #[test]
    fn borda_repete_a_cor_para_nao_vazar_fundo() {
        let miniatura = abrir(&png(100, 50)).unwrap();
        let pontos = miniatura.placa.as_bytes(0).unwrap();
        let ponto = |x: usize, y: usize| &pontos[(y * 256 + x) * 4..][..4];
        assert_eq!(ponto(100, 10), [30, 20, 10, 255]);
        assert_eq!(ponto(10, 50), [30, 20, 10, 255]);
    }

    #[test]
    fn placa_cresce_para_a_imagem_caber_no_lugar() {
        let miniatura = abrir(&png(128, 256)).unwrap();
        let lugar = Bounds::new(point(px(5.0), px(7.0)), size(px(100.0), px(200.0)));
        let placa = miniatura.placa_em(lugar);
        assert_eq!(placa.origin, lugar.origin);
        assert_eq!(placa.size, size(px(200.0), px(200.0)));
    }
}
