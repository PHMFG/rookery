use std::f32::consts::FRAC_1_SQRT_2;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use gpui::{Bounds, Pixels, RenderImage, point, size};
use image::{DynamicImage, Frame, ImageBuffer, Pixel, Rgb, Rgba, RgbaImage};

const MAIOR_BASE: u32 = 4096;
const MENOR_DEGRAU: u32 = 256;
const QUASE_IGUAL: f32 = 1.001;
const MIOLO: u32 = 510;
const BORDA: u32 = 1;
const PLACA: u32 = MIOLO + 2 * BORDA;

pub(super) type Abrir = Arc<dyn Fn() -> Option<DynamicImage> + Send + Sync>;

pub(super) enum Pontos {
    SemOpacidade(ImageBuffer<Rgb<u8>, Vec<u8>>),
    ComOpacidade(RgbaImage),
}

impl Pontos {
    fn novos(imagem: DynamicImage) -> Option<Self> {
        if imagem.width() == 0 || imagem.height() == 0 {
            return None;
        }
        Some(if imagem.color().has_alpha() {
            Self::ComOpacidade(imagem.into_rgba8())
        } else {
            Self::SemOpacidade(imagem.into_rgb8())
        })
    }

    pub fn medida(&self) -> (u32, u32) {
        match self {
            Self::SemOpacidade(pontos) => pontos.dimensions(),
            Self::ComOpacidade(pontos) => pontos.dimensions(),
        }
    }

    fn opacos(&self) -> bool {
        match self {
            Self::SemOpacidade(_) => true,
            Self::ComOpacidade(pontos) => pontos.pixels().all(|ponto| ponto[3] == u8::MAX),
        }
    }

    fn reduzidos(&self, lado: u32) -> RgbaImage {
        let (largura, altura) = self.medida();
        let maior = largura.max(altura);
        let novo = |medida: u32| {
            let reduzida = u64::from(medida) * u64::from(lado.min(maior)) / u64::from(maior);
            (reduzida as u32).max(1)
        };
        let (largura, altura) = (novo(largura), novo(altura));
        let mut reduzidos = match self {
            Self::SemOpacidade(pontos) => reduzir(pontos, largura, altura),
            Self::ComOpacidade(pontos) => reduzir(pontos, largura, altura),
        };
        for ponto in reduzidos.pixels_mut() {
            *ponto = azul_primeiro(*ponto);
        }
        reduzidos
    }

    pub fn cortar(&self, endereco: Endereco) -> Arc<RenderImage> {
        let placa = match self {
            Self::SemOpacidade(pontos) => cortar_de(pontos, endereco),
            Self::ComOpacidade(pontos) => estender_cor(cortar_de(pontos, endereco)),
        };
        em_placa(placa)
    }
}

pub(super) fn abrir(abrir: &Abrir) -> Option<Pontos> {
    catch_unwind(AssertUnwindSafe(|| Pontos::novos(abrir()?)))
        .ok()
        .flatten()
}

fn em_placa(pontos: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![Frame::new(pontos)]))
}

fn azul_primeiro(ponto: Rgba<u8>) -> Rgba<u8> {
    let Rgba([vermelho, verde, azul, opacidade]) = ponto;
    Rgba([azul, verde, vermelho, opacidade])
}

fn reduzir<P: Pixel<Subpixel = u8>>(
    pontos: &ImageBuffer<P, Vec<u8>>,
    largura: u32,
    altura: u32,
) -> RgbaImage {
    let faixa = |lugar: u32, novos: u32, total: u32| {
        let comeco =
            |lugar: u32| (u64::from(lugar) * u64::from(total)).div_ceil(u64::from(novos)) as u32;
        comeco(lugar)..comeco(lugar + 1)
    };
    RgbaImage::from_fn(largura, altura, |coluna, linha| {
        media(
            pontos,
            faixa(coluna, largura, pontos.width()),
            faixa(linha, altura, pontos.height()),
        )
    })
}

fn estender_cor(pontos: RgbaImage) -> RgbaImage {
    let em_volta = |lugar: u32, total: u32| lugar.saturating_sub(1)..(lugar + 2).min(total);
    let mut estendidos = pontos.clone();
    for (x, y, ponto) in estendidos.enumerate_pixels_mut() {
        if ponto[3] == 0 {
            let colunas = em_volta(x, pontos.width());
            let linhas = em_volta(y, pontos.height());
            let Rgba([azul, verde, vermelho, _]) = media(&pontos, colunas, linhas);
            *ponto = Rgba([azul, verde, vermelho, 0]);
        }
    }
    estendidos
}

#[derive(Clone)]
pub(super) struct Base {
    degraus: Vec<Arc<RenderImage>>,
    pub lado: u32,
    pub medida: (u32, u32),
    pub opaca: bool,
}

pub(super) fn lado_da_base(na_tela: f32) -> u32 {
    (na_tela.ceil() as u32)
        .clamp(MENOR_DEGRAU, MAIOR_BASE)
        .next_multiple_of(MENOR_DEGRAU)
}

impl Base {
    pub fn nova(pontos: &Pontos, lado: u32) -> Self {
        let opaca = pontos.opacos();
        let em_degrau = |pontos| em_placa(if opaca { pontos } else { estender_cor(pontos) });
        let mut degrau = pontos.reduzidos(lado);
        let mut degraus = Vec::new();
        while degrau.width().max(degrau.height()) > MENOR_DEGRAU {
            let (largura, altura) = (degrau.width() / 2, degrau.height() / 2);
            let menor = reduzir(&degrau, largura.max(1), altura.max(1));
            degraus.push(em_degrau(std::mem::replace(&mut degrau, menor)));
        }
        degraus.push(em_degrau(degrau));
        Self {
            degraus,
            lado,
            medida: pontos.medida(),
            opaca,
        }
    }

    pub fn basta_para(&self, zoom: f32) -> bool {
        let (largura, altura) = self.medida;
        let maior = largura.max(altura);
        maior <= self.lado || zoom * maior as f32 <= self.lado as f32 * QUASE_IGUAL
    }

    pub fn pode_crescer(&self, lado: u32) -> bool {
        lado > self.lado
    }

    pub fn degrau(&self, zoom: f32) -> Option<&Arc<RenderImage>> {
        let bastante = zoom * self.medida.0 as f32 * FRAC_1_SQRT_2;
        self.degraus
            .iter()
            .rev()
            .find(|degrau| degrau.size(0).width.0 as f32 >= bastante)
            .or(self.degraus.first())
    }

    pub fn imagens(&self) -> impl Iterator<Item = Arc<RenderImage>> + '_ {
        self.degraus.iter().cloned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Endereco {
    pub nivel: u32,
    pub coluna: u32,
    pub linha: u32,
}

#[derive(Clone, Copy)]
pub(super) struct Grade {
    pub medida: (u32, u32),
    pub lugar: Bounds<Pixels>,
}

impl Grade {
    pub fn nivel(zoom: f32) -> u32 {
        (1.0 / zoom).log2().round().max(0.0) as u32
    }

    pub fn a_vista(&self, nivel: u32, area: Bounds<Pixels>, folga: u32) -> Vec<Endereco> {
        let vista = self.lugar.intersect(&area);
        if vista.size.width <= Pixels::ZERO || vista.size.height <= Pixels::ZERO {
            return Vec::new();
        }
        let eixo = |de: f32, ate: f32, pontos: u32| {
            let blocos = no_nivel(pontos, nivel).div_ceil(MIOLO);
            let por_bloco = (MIOLO << nivel) as f32 / pontos as f32;
            let primeiro = ((de / por_bloco) as u32).saturating_sub(folga);
            let ultimo = (ate / por_bloco).ceil() as u32 + folga;
            primeiro.min(blocos - 1)..ultimo.clamp(1, blocos)
        };
        let fracao = |lado: Pixels, comeco: Pixels, inteiro: Pixels| (lado - comeco) / inteiro;
        let (origem, inteira) = (self.lugar.origin, self.lugar.size);
        let colunas = eixo(
            fracao(vista.left(), origem.x, inteira.width),
            fracao(vista.right(), origem.x, inteira.width),
            self.medida.0,
        );
        let linhas = eixo(
            fracao(vista.top(), origem.y, inteira.height),
            fracao(vista.bottom(), origem.y, inteira.height),
            self.medida.1,
        );
        linhas
            .flat_map(|linha| {
                colunas.clone().map(move |coluna| Endereco {
                    nivel,
                    coluna,
                    linha,
                })
            })
            .collect()
    }

    pub fn miolo(&self, endereco: Endereco) -> Bounds<Pixels> {
        let passo = MIOLO << endereco.nivel;
        let canto = |coluna: u32, linha: u32| {
            let x = (coluna * passo).min(self.medida.0) as f32 / self.medida.0 as f32;
            let y = (linha * passo).min(self.medida.1) as f32 / self.medida.1 as f32;
            self.lugar.origin + point(self.lugar.size.width * x, self.lugar.size.height * y)
        };
        Bounds::from_corners(
            canto(endereco.coluna, endereco.linha),
            canto(endereco.coluna + 1, endereco.linha + 1),
        )
    }

    pub fn placa(&self, endereco: Endereco, placa: &RenderImage) -> Bounds<Pixels> {
        let miolo = self.miolo(endereco);
        let pontos = placa.size(0);
        let texel = |lado: Pixels, pontos: i32| lado / (pontos - 2 * BORDA as i32) as f32;
        let (coluna, linha) = (
            texel(miolo.size.width, pontos.width.0),
            texel(miolo.size.height, pontos.height.0),
        );
        Bounds::new(
            miolo.origin - point(coluna, linha) * BORDA as f32,
            size(
                coluna * pontos.width.0 as f32,
                linha * pontos.height.0 as f32,
            ),
        )
    }
}

fn no_nivel(pontos: u32, nivel: u32) -> u32 {
    pontos.div_ceil(1 << nivel).max(1)
}

fn cortar_de<P: Pixel<Subpixel = u8>>(
    pontos: &ImageBuffer<P, Vec<u8>>,
    endereco: Endereco,
) -> RgbaImage {
    let nivel = endereco.nivel;
    let eixo = |total: u32, bloco: u32| {
        let total = no_nivel(total, nivel);
        let inicio = bloco * MIOLO;
        let miolo = MIOLO.min(total - inicio);
        (0..miolo + 2 * BORDA)
            .map(move |lugar| (inicio + lugar).saturating_sub(BORDA).min(total - 1))
            .collect::<Vec<_>>()
    };
    let colunas = eixo(pontos.width(), endereco.coluna);
    let linhas = eixo(pontos.height(), endereco.linha);
    let faixa = |lugar: u32, total: u32| lugar << nivel..((lugar + 1) << nivel).min(total);
    let mut placa = RgbaImage::new(colunas.len() as u32, linhas.len() as u32);
    for (destino, (linha, coluna)) in placa.pixels_mut().zip(
        linhas
            .iter()
            .flat_map(|linha| colunas.iter().map(move |coluna| (*linha, *coluna))),
    ) {
        *destino = azul_primeiro(media(
            pontos,
            faixa(coluna, pontos.width()),
            faixa(linha, pontos.height()),
        ));
    }
    debug_assert!(placa.width() <= PLACA && placa.height() <= PLACA);
    placa
}

fn media<P: Pixel<Subpixel = u8>>(
    pontos: &ImageBuffer<P, Vec<u8>>,
    colunas: Range<u32>,
    linhas: Range<u32>,
) -> Rgba<u8> {
    let quantos = u64::from(colunas.end - colunas.start) * u64::from(linhas.end - linhas.start);
    if quantos == 1 {
        return pontos.get_pixel(colunas.start, linhas.start).to_rgba();
    }
    let canais = usize::from(P::CHANNEL_COUNT);
    let (mut soma, mut opacidade) = ([0_u64; 3], 0_u64);
    let por_linha = pontos.width() as usize * canais;
    for y in linhas {
        let inicio = y as usize * por_linha;
        let trecho = &pontos.as_raw()
            [inicio + colunas.start as usize * canais..inicio + colunas.end as usize * canais];
        for ponto in trecho.chunks_exact(canais) {
            let peso = ponto
                .get(3)
                .map_or(u64::from(u8::MAX), |peso| u64::from(*peso));
            for (soma, canal) in soma.iter_mut().zip(ponto) {
                *soma += u64::from(*canal) * peso;
            }
            opacidade += peso;
        }
    }
    let dividir = |soma: u64, por: u64| ((soma + por / 2) / por.max(1)) as u8;
    let [vermelho, verde, azul] = soma.map(|soma| dividir(soma, opacidade));
    Rgba([vermelho, verde, azul, dividir(opacidade, quantos)])
}

#[cfg(test)]
mod testes {
    use gpui::px;
    use image::RgbImage;

    use super::*;

    fn variada(largura: u32, altura: u32) -> Pontos {
        let pontos = RgbImage::from_fn(largura, altura, |x, y| Rgb(cor(x, y)));
        Pontos::novos(pontos.into()).unwrap()
    }

    fn cor(x: u32, y: u32) -> [u8; 3] {
        [x as u8, y as u8, (x / 256 + y / 256 * 16) as u8]
    }

    fn em(placa: &RenderImage, coluna: u32, linha: u32) -> [u8; 4] {
        let largura = placa.size(0).width.0 as u32;
        let pontos = placa.as_bytes(0).unwrap().as_chunks::<4>().0;
        pontos[(linha * largura + coluna) as usize]
    }

    fn grade(largura: u32, altura: u32, zoom: f32) -> Grade {
        let lugar = size(px(largura as f32 * zoom), px(altura as f32 * zoom));
        Grade {
            medida: (largura, altura),
            lugar: Bounds::new(point(px(-40.0), px(12.0)), lugar),
        }
    }

    #[test]
    fn o_bloco_do_tamanho_real_tem_os_pontos_da_imagem_e_a_borda_do_vizinho() {
        let pontos = variada(1100, 700);
        for (coluna, linha) in [(0, 0), (1, 0), (2, 1)] {
            let bloco = pontos.cortar(Endereco {
                nivel: 0,
                coluna,
                linha,
            });
            let medida = bloco.size(0);
            for lugar_y in [0, 1, medida.height.0 as u32 - 1] {
                for lugar_x in [0, 1, medida.width.0 as u32 - 1] {
                    let x = (coluna * MIOLO + lugar_x).saturating_sub(1).min(1099);
                    let y = (linha * MIOLO + lugar_y).saturating_sub(1).min(699);
                    let [vermelho, verde, azul] = cor(x, y);
                    assert_eq!(em(&bloco, lugar_x, lugar_y), [azul, verde, vermelho, 255]);
                }
            }
        }
    }

    #[test]
    fn o_bloco_reduzido_tem_a_media_dos_pontos_que_junta() {
        let mut pontos = RgbaImage::new(1027, 3);
        for (x, _, ponto) in pontos.enumerate_pixels_mut() {
            *ponto = Rgba([if x % 2 == 0 { 100 } else { 200 }, 40, 0, 80]);
        }
        let bloco = Pontos::novos(pontos.into()).unwrap().cortar(Endereco {
            nivel: 1,
            coluna: 1,
            linha: 0,
        });
        assert_eq!(bloco.size(0).width.0, 4 + 2);
        assert_eq!(em(&bloco, 1, 1), [0, 40, 150, 80]);
        assert_eq!(em(&bloco, 4, 2), [0, 40, 100, 80], "a sobra da borda");
    }

    #[test]
    fn ponto_transparente_leva_a_cor_do_vizinho_para_a_borda_nao_escurecer() {
        let pontos = RgbaImage::from_fn(600, 600, |x, _| {
            Rgba(if x < 300 { [240, 120, 60, 255] } else { [0; 4] })
        });
        let pontos = Pontos::novos(pontos.into()).unwrap();
        let bloco = pontos.cortar(Endereco {
            nivel: 0,
            coluna: 0,
            linha: 0,
        });
        let base = Base::nova(&pontos, 1024);
        for (placa, primeiro) in [(&bloco, 301), (&base.degraus[0], 300)] {
            assert_eq!(em(placa, primeiro - 1, 200), [60, 120, 240, 255]);
            assert_eq!(em(placa, primeiro, 200), [60, 120, 240, 0]);
            assert_eq!(em(placa, primeiro + 1, 200), [0; 4]);
        }
    }

    #[test]
    fn os_blocos_cobrem_a_imagem_sem_vao() {
        for zoom in [1.0, 0.5, 0.31] {
            let grade = grade(1500, 1100, zoom);
            let nivel = Grade::nivel(zoom);
            let todos = grade.a_vista(nivel, grade.lugar, 0);
            let area: f32 = todos
                .iter()
                .map(|endereco| grade.miolo(*endereco).size)
                .map(|medida| f32::from(medida.width) * f32::from(medida.height))
                .sum();
            let inteira = 1500.0 * 1100.0 * zoom * zoom;
            assert!((area / inteira - 1.0).abs() < 1e-4, "{area} de {inteira}");
        }
    }

    #[test]
    fn no_tamanho_real_cada_ponto_do_bloco_cai_em_um_ponto_da_tela() {
        let (pontos, grade) = (variada(1500, 1100), grade(1500, 1100, 1.0));
        for endereco in grade.a_vista(0, grade.lugar, 0) {
            let bloco = pontos.cortar(endereco);
            let placa = grade.placa(endereco, &bloco);
            let medida = bloco.size(0);
            assert!((f32::from(placa.size.width) - medida.width.0 as f32).abs() < 0.01);
            assert!((f32::from(placa.size.height) - medida.height.0 as f32).abs() < 0.01);
        }
    }

    #[test]
    fn so_pede_os_blocos_que_aparecem() {
        let grade = grade(20_000, 20_000, 1.0);
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(1000.0), px(600.0)));
        let a_vista = grade.a_vista(0, area, 0);
        assert_eq!(a_vista.len(), 3 * 2);
        assert!(
            a_vista
                .iter()
                .all(|bloco| grade.miolo(*bloco).intersects(&area))
        );
        let fora = Bounds::new(point(px(-900.0), px(0.0)), size(px(100.0), px(100.0)));
        assert!(grade.a_vista(0, fora, 0).is_empty());
    }

    #[test]
    fn a_base_cabe_na_placa_de_video_e_tem_um_degrau_para_cada_tamanho() {
        let base = Base::nova(&variada(5000, 1000), 2048);
        assert_eq!(base.medida, (5000, 1000));
        let largura = |zoom| base.degrau(zoom).unwrap().size(0).width.0;
        assert_eq!(largura(1.0), 2048);
        assert_eq!(largura(0.3), 2048);
        assert_eq!(largura(0.2), 1024);
        assert_eq!(largura(0.01), 256);
        assert!(base.basta_para(0.4) && !base.basta_para(0.5));
        assert!(Base::nova(&variada(300, 200), 512).basta_para(4.0));
    }

    #[test]
    fn o_lado_da_base_acompanha_o_espaco_ate_o_limite() {
        assert_eq!(lado_da_base(0.0), 256);
        assert_eq!(lado_da_base(1936.0), 2048);
        assert_eq!(lado_da_base(2048.0), 2048);
        assert_eq!(lado_da_base(6016.0), 4096);
    }

    #[test]
    fn imagem_vazia_ou_que_derruba_o_leitor_nao_abre() {
        let vazia: Abrir = Arc::new(|| Some(DynamicImage::new_rgb8(0, 3)));
        assert!(abrir(&vazia).is_none());
        let derruba: Abrir = Arc::new(|| panic!("arquivo estragado"));
        assert!(abrir(&derruba).is_none());
    }

    #[test]
    fn ponto_transparente_nao_pesa_na_cor_dos_vizinhos() {
        let pontos = RgbaImage::from_fn(2048, 2048, |x, _| {
            Rgba(if x % 2 == 0 {
                [240, 120, 60, 255]
            } else {
                [0; 4]
            })
        });
        let pontos = Pontos::novos(pontos.into()).unwrap();
        let bloco = pontos.cortar(Endereco {
            nivel: 1,
            coluna: 0,
            linha: 0,
        });
        let base = Base::nova(&pontos, 1024);
        for placa in base.degraus.iter().chain([&bloco]) {
            assert_eq!(em(placa, 100, 100), [60, 120, 240, 128]);
        }
    }
}
