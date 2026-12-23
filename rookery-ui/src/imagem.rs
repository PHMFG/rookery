use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use gpui::{Bounds, Pixels, RenderImage, point, px, size};
use image::{ColorType, DynamicImage, Frame, ImageDecoder, ImageReader, RgbaImage};

const LADO: usize = 256;
const BORDA: usize = 1;
const BYTES_NA_PLACA: usize = 4;
const LINHA_DA_PLACA: usize = LADO * BYTES_NA_PLACA;
const MENOR_CORTE: Pixels = px(1.0);

#[derive(Clone)]
pub(crate) struct Miniatura {
    pub placa: Arc<RenderImage>,
    largura: Eixo,
    altura: Eixo,
}

impl Miniatura {
    pub fn placa_cobrindo(&self, lugar: Bounds<Pixels>) -> Bounds<Pixels> {
        let proporcao = self.altura.pontos as f32 / self.largura.pontos as f32;
        self.placa_em(cobrir(lugar, proporcao))
    }

    fn placa_em(&self, lugar: Bounds<Pixels>) -> Bounds<Pixels> {
        let coluna = lugar.size.width / self.largura.a_mostra as f32;
        let linha = lugar.size.height / self.altura.a_mostra as f32;
        Bounds::new(
            lugar.origin - point(coluna, linha) * BORDA as f32,
            size(coluna * LADO as f32, linha * LADO as f32),
        )
    }
}

pub(crate) fn cobrir(lugar: Bounds<Pixels>, altura_por_largura: f32) -> Bounds<Pixels> {
    let medida = lugar.size;
    let largura = medida.width.max(medida.height / altura_por_largura);
    let inteira = size(largura, largura * altura_por_largura);
    let sobra = (inteira.width - medida.width).max(inteira.height - medida.height);
    if sobra < MENOR_CORTE {
        return lugar;
    }
    Bounds::centered_at(lugar.center(), inteira)
}

#[derive(Clone, Copy)]
struct Eixo {
    comeco: usize,
    pontos: usize,
    a_mostra: usize,
}

impl Eixo {
    fn novo(pontos: u32) -> Option<Self> {
        let pontos = pontos as usize;
        match pontos {
            0 => None,
            _ if pontos + 2 * BORDA <= LADO => Some(Self {
                comeco: BORDA,
                pontos,
                a_mostra: pontos,
            }),
            _ if pontos <= LADO => Some(Self {
                comeco: 0,
                pontos,
                a_mostra: pontos - 2 * BORDA,
            }),
            _ => None,
        }
    }

    fn origem(self, lugar: usize) -> usize {
        lugar.saturating_sub(self.comeco).min(self.pontos - 1)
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
        ColorType::Rgb8 if largura.max(altura) as usize <= LADO => 3,
        ColorType::Rgba8 if largura.max(altura) as usize <= LADO => 4,
        _ => return reduzir(decodificador),
    };
    em_placa((largura, altura), bytes_por_ponto, |pontos| {
        decodificador.read_image(pontos).ok()
    })
}

fn reduzir(decodificador: impl ImageDecoder) -> Option<Miniatura> {
    let pontos = DynamicImage::from_decoder(decodificador)
        .ok()?
        .thumbnail(LADO as u32, LADO as u32)
        .into_rgba8();
    em_placa(pontos.dimensions(), BYTES_NA_PLACA, |lugar| {
        lugar.copy_from_slice(pontos.as_raw());
        Some(())
    })
}

fn em_placa(
    (largura, altura): (u32, u32),
    bytes_por_ponto: usize,
    ler: impl FnOnce(&mut [u8]) -> Option<()>,
) -> Option<Miniatura> {
    let (largura, altura) = (Eixo::novo(largura)?, Eixo::novo(altura)?);
    let mut placa = RgbaImage::new(LADO as u32, LADO as u32);
    let pontos = placa.as_mut();
    let bytes_da_linha = largura.pontos * bytes_por_ponto;
    let lidos = pontos.len() - bytes_da_linha * altura.pontos;
    ler(&mut pontos[lidos..])?;
    let mut linha = [0; LINHA_DA_PLACA];
    for numero in 0..altura.pontos {
        let origem = lidos + numero * bytes_da_linha;
        linha[..bytes_da_linha].copy_from_slice(&pontos[origem..origem + bytes_da_linha]);
        let destino = (altura.comeco + numero) * LINHA_DA_PLACA;
        espalhar(
            &linha[..bytes_da_linha],
            bytes_por_ponto,
            largura,
            &mut pontos[destino..destino + LINHA_DA_PLACA],
        );
    }
    let preenchidas = altura.comeco..altura.comeco + altura.pontos;
    for numero in (0..LADO).filter(|numero| !preenchidas.contains(numero)) {
        let origem = (altura.comeco + altura.origem(numero)) * LINHA_DA_PLACA;
        pontos.copy_within(origem..origem + LINHA_DA_PLACA, numero * LINHA_DA_PLACA);
    }
    Some(Miniatura {
        placa: Arc::new(RenderImage::new(vec![Frame::new(placa)])),
        largura,
        altura,
    })
}

fn espalhar(origem: &[u8], bytes_por_ponto: usize, largura: Eixo, destino: &mut [u8]) {
    let (lugares, _) = destino.as_chunks_mut::<BYTES_NA_PLACA>();
    for (coluna, lugar) in lugares.iter_mut().enumerate() {
        let ponto = &origem[largura.origem(coluna) * bytes_por_ponto..][..bytes_por_ponto];
        let opacidade = ponto.get(3).copied().unwrap_or(u8::MAX);
        *lugar = [ponto[2], ponto[1], ponto[0], opacidade];
    }
}

#[cfg(test)]
mod testes {
    use image::{ImageFormat, Rgba};

    use super::*;

    impl Eixo {
        fn meio(self) -> f32 {
            BORDA as f32 + self.a_mostra as f32 / 2.0
        }
    }

    const MEDIDAS: [(u32, u32); 8] = [
        (1, 1),
        (16, 16),
        (73, 51),
        (254, 100),
        (255, 256),
        (256, 100),
        (30, 256),
        (256, 256),
    ];

    fn png(largura: u32, altura: u32) -> Vec<u8> {
        gravar(
            &DynamicImage::ImageRgba8(variada(largura, altura))
                .into_rgb8()
                .into(),
        )
    }

    fn variada(largura: u32, altura: u32) -> RgbaImage {
        RgbaImage::from_fn(largura, altura, |x, y| {
            Rgba([x as u8, y as u8, (x + y) as u8, (x ^ y) as u8])
        })
    }

    fn gravar(imagem: &DynamicImage) -> Vec<u8> {
        let mut dados = Cursor::new(Vec::new());
        imagem.write_to(&mut dados, ImageFormat::Png).unwrap();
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
    fn cada_ponto_da_foto_chega_na_cor_certa_e_a_borda_repete_o_mais_perto() {
        for (largura, altura) in MEDIDAS {
            for com_opacidade in [false, true] {
                let foto = variada(largura, altura);
                let dados = if com_opacidade {
                    gravar(&foto.clone().into())
                } else {
                    png(largura, altura)
                };
                let miniatura = abrir(&dados).unwrap();
                let pontos = miniatura.placa.as_bytes(0).unwrap();
                let perto = |lugar: usize, comeco: usize, total: u32| {
                    (lugar.saturating_sub(comeco) as u32).min(total - 1)
                };
                for (numero, ponto) in pontos.as_chunks::<4>().0.iter().enumerate() {
                    let x = perto(numero % LADO, miniatura.largura.comeco, largura);
                    let y = perto(numero / LADO, miniatura.altura.comeco, altura);
                    let Rgba([vermelho, verde, azul, opacidade]) = *foto.get_pixel(x, y);
                    let opacidade = if com_opacidade { opacidade } else { 255 };
                    assert_eq!(*ponto, [azul, verde, vermelho, opacidade]);
                }
            }
        }
    }

    #[test]
    fn foto_nunca_encosta_na_vizinha_da_memoria_de_video() {
        for (largura, altura) in MEDIDAS {
            let miniatura = abrir(&png(largura, altura)).unwrap();
            for eixo in [miniatura.largura, miniatura.altura] {
                assert!(BORDA + eixo.a_mostra < LADO);
                assert!(eixo.pontos - eixo.a_mostra <= 2 * BORDA);
            }
        }
    }

    #[test]
    fn foto_pequena_aparece_inteira() {
        let miniatura = abrir(&png(16, 16)).unwrap();
        assert_eq!(miniatura.largura.a_mostra, 16);
        assert_eq!(miniatura.altura.a_mostra, 16);
    }

    #[test]
    fn placa_cresce_para_a_foto_caber_no_lugar_e_a_borda_ficar_de_fora() {
        let miniatura = abrir(&png(128, 64)).unwrap();
        let lugar = Bounds::new(point(px(5.0), px(7.0)), size(px(256.0), px(64.0)));
        let placa = miniatura.placa_em(lugar);
        assert_eq!(placa.origin, point(px(3.0), px(6.0)));
        assert_eq!(placa.size, size(px(512.0), px(256.0)));
    }

    #[test]
    fn em_um_quadro_de_outra_forma_a_foto_e_cortada_e_nao_deformada() {
        for (largura, altura) in [(256, 100), (30, 200), (128, 128)] {
            let miniatura = abrir(&png(largura, altura)).unwrap();
            let quadro = Bounds::new(point(px(5.0), px(7.0)), size(px(180.0), px(180.0)));
            let placa = miniatura.placa_cobrindo(quadro);
            let deformada = (placa.size.width / placa.size.height - 1.0).abs();
            assert!(deformada <= 2.0 * BORDA as f32 / (LADO - 2 * BORDA) as f32);
            assert!(placa.contains(&quadro.origin) && placa.contains(&quadro.bottom_right()));
            let meio_da_foto = placa.origin
                + point(
                    placa.size.width * (miniatura.largura.meio() / LADO as f32),
                    placa.size.height * (miniatura.altura.meio() / LADO as f32),
                );
            let desvio = meio_da_foto - quadro.center();
            assert!(desvio.x.abs() < px(0.01) && desvio.y.abs() < px(0.01));
        }
    }

    #[test]
    fn no_quadro_da_propria_forma_a_foto_aparece_inteira() {
        let miniatura = abrir(&png(256, 171)).unwrap();
        for largura in [120.0, 183.3, 320.0] {
            let altura = f32::round(largura * 2.0 / 3.0);
            let lugar = Bounds::new(point(px(5.0), px(7.0)), size(px(largura), px(altura)));
            assert_eq!(miniatura.placa_cobrindo(lugar), miniatura.placa_em(lugar));
        }
    }
}
