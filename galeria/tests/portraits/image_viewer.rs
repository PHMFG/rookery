use std::fs;
use std::io::Cursor;
use std::process::Command;
use std::time::{Duration, Instant};

use gpui::{AppContext, Bounds, Entity, HeadlessAppContext, Pixels, Point, point, px, size};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, load_from_memory};
use rookery_tokens::{Brand, ColorMode, neutral};
use rookery_ui::{Foto, Movimento, PontoDaImagem, Visor, iniciar, trocar_movimento};

use crate::image_page::Imagem;
use crate::stopwatch::{Prova, memoria};
use crate::{Fundo, NOMES, VISOR, sem_janela};

pub(crate) const ZOOMS: [(&str, Option<f32>); 2] = [("visor", None), ("visor-de-perto", Some(1.0))];
const TELA: (f32, f32) = (672.0, 480.0);
const JANELA: (f32, f32) = (1280.0, 800.0);
const FOTO: &str = "ROOKERY_FOTO";
const CAMINHO: &str = "ROOKERY_CAMINHO_DA_FOTO";

struct Arquivo {
    nome: &'static str,
    largura: u32,
    altura: u32,
}

const FOTOS: [Arquivo; 2] = [
    Arquivo {
        nome: "24 milhões de pontos",
        largura: 6000,
        altura: 4000,
    },
    Arquivo {
        nome: "108 milhões de pontos",
        largura: 18_000,
        altura: 6000,
    },
];
const QUADROS: usize = 240;
const CANTO: u32 = 16;
const SAI_DA_MEMORIA: Duration = Duration::from_secs(3);
const COR_DA_FAIXA: [u8; 3] = [240, 120, 60];
const FAIXA: u32 = 90;

pub(crate) fn fotografar(zoom: Option<f32>) -> Vec<(RgbaImage, &'static str)> {
    let mut cx = sem_janela();
    NOMES
        .into_iter()
        .map(|(modo, sufixo)| {
            preparar(&mut cx, modo);
            let mut guardada = None;
            let janela = cx
                .open_window(size(px(TELA.0), px(TELA.1)), |_, cx| {
                    let imagem = cx.new(Imagem::nova);
                    guardada = Some(imagem.clone());
                    cx.new(|_| Fundo {
                        conteudo: imagem.into(),
                    })
                })
                .expect("a janela sem tela abre");
            cx.run_until_parked();
            if let (Some(zoom), Some(imagem)) = (zoom, guardada) {
                cx.update(|cx| {
                    let visor = imagem.read(cx).visor.clone();
                    visor.update(cx, |visor, cx| visor.trocar_zoom(zoom, cx));
                });
                cx.run_until_parked();
            }
            let retrato = cx
                .capture_screenshot(janela.into())
                .expect("a placa de vídeo desenha");
            (retrato, sufixo)
        })
        .collect()
}

fn preparar(cx: &mut HeadlessAppContext, modo: ColorMode) {
    cx.update(|cx| {
        iniciar(cx, Brand::NEUTRAL, modo).expect("as fontes vêm no pacote");
        trocar_movimento(cx, Movimento::Reduzido);
    });
}

fn ponto(x: u32, y: u32) -> Rgb<u8> {
    Rgb([x as u8, y as u8, (x / 256 + y / 256 * 16) as u8])
}

fn gravada(largura: u32, altura: u32, formato: ImageFormat) -> Vec<u8> {
    let mut dados = Cursor::new(Vec::new());
    RgbImage::from_fn(largura, altura, ponto)
        .write_to(&mut dados, formato)
        .expect("a imagem é gravada na memória");
    dados.into_inner()
}

fn abrir_visor(
    cx: &mut HeadlessAppContext,
    proporcao: f32,
    abrir: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static,
) -> (Entity<Visor>, gpui::AnyWindowHandle) {
    let mut guardado = None;
    let janela = cx
        .open_window(size(px(JANELA.0), px(JANELA.1)), |janela, cx| {
            janela.activate_window();
            let visor = cx.new(|cx| {
                let mut visor = Visor::novo(cx);
                let foto = Foto::nova("prova", neutral::N300, Bounds::default(), proporcao);
                visor.mostrar(foto, abrir, cx);
                visor
            });
            guardado = Some(visor.clone());
            cx.new(|_| Fundo {
                conteudo: visor.into(),
            })
        })
        .expect("a janela sem tela abre");
    (guardado.expect("o visor foi montado"), janela.into())
}

fn mudar(
    cx: &mut HeadlessAppContext,
    visor: &Entity<Visor>,
    mudanca: impl FnOnce(&mut Visor, &mut gpui::Context<Visor>),
) -> f64 {
    let inicio = Instant::now();
    cx.update(|cx| visor.update(cx, mudanca));
    cx.run_until_parked();
    inicio.elapsed().as_secs_f64() * 1000.0
}

fn em_mega() -> f64 {
    memoria().unwrap_or_default()
}

pub(crate) fn cronometrar() {
    if let Ok(qual) = std::env::var(FOTO) {
        let qual: usize = qual.parse().expect("a foto é um número");
        return medir(&FOTOS[qual]);
    }
    comparar_com_o_original();
    conferir_transparencia();
    let pasta = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let programa = std::env::current_exe().expect("o programa sabe onde está");
    for (qual, foto) in FOTOS.iter().enumerate() {
        let caminho = pasta.path().join(format!("{qual}.jpg"));
        let dados = gravada(foto.largura, foto.altura, ImageFormat::Jpeg);
        fs::write(&caminho, dados).expect("a pasta temporária aceita escrita");
        let saida = Command::new(&programa)
            .arg(VISOR)
            .env(FOTO, qual.to_string())
            .env(CAMINHO, &caminho)
            .status();
        assert!(saida.is_ok_and(|saida| saida.success()), "{}", foto.nome);
    }
}

fn medir(foto: &Arquivo) {
    let nome = foto.nome;
    let caminho = std::env::var(CAMINHO).expect("quem chama diz onde está a foto");
    let mut cx = sem_janela();
    preparar(&mut cx, ColorMode::Light);
    let proporcao = foto.altura as f32 / foto.largura as f32;
    let (visor, janela) = abrir_visor(&mut cx, proporcao, move || image::open(&caminho).ok());
    println!("{nome}: {:.1} MB antes de abrir", em_mega());
    let abriu = mudar(&mut cx, &visor, |_, cx| cx.notify());
    println!(
        "{nome}: abre em {abriu:.0} ms, {:.1} MB com a imagem inteira na tela",
        em_mega()
    );
    cx.advance_clock(SAI_DA_MEMORIA);
    cx.run_until_parked();
    println!("{nome}: {:.1} MB com a imagem parada", em_mega());
    let nitida = mudar(&mut cx, &visor, |visor, cx| visor.trocar_zoom(1.0, cx));
    println!(
        "{nome}: nítida em {nitida:.0} ms, {:.1} MB no tamanho real",
        em_mega()
    );
    let mut prova = Prova {
        cx: &mut cx,
        janela,
    };
    arrastar(&mut prova, &format!("{nome}: arrastando"));
    println!("{nome}: {:.1} MB depois de arrastar", em_mega());
    aproximar(&mut prova, &visor, &format!("{nome}: aproximando"));
    mudar(&mut cx, &visor, Visor::mostrar_inteira);
    cx.advance_clock(SAI_DA_MEMORIA);
    cx.run_until_parked();
    println!("{nome}: {:.1} MB de volta à imagem inteira", em_mega());
}

fn arrastar(prova: &mut Prova, nome: &str) {
    let janela = prova.janela;
    let meio = point(px(JANELA.0 / 2.0), px(JANELA.1 / 2.0));
    let mut passos = 0_usize;
    prova.medir_mudando(nome, QUADROS, move |cx| {
        passos += 1;
        let sentido = if passos <= QUADROS / 2 { -1.0 } else { 1.0 };
        rolar(
            cx,
            janela,
            meio,
            point(px(24.0 * sentido), px(9.0 * sentido)),
        );
    });
}

fn rolar(
    cx: &mut HeadlessAppContext,
    janela: gpui::AnyWindowHandle,
    position: Point<Pixels>,
    passo: Point<Pixels>,
) {
    let evento = gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(passo),
        ..gpui::ScrollEvent::default()
    };
    cx.update_window(janela, |_, janela, cx| {
        janela.dispatch_event(gpui::InputEvent::to_platform_input(evento), cx);
    })
    .expect("a janela sem tela está aberta");
}

fn aproximar(prova: &mut Prova, visor: &Entity<Visor>, nome: &str) {
    let visor = visor.clone();
    let mut passos = 0_usize;
    prova.medir_mudando(nome, QUADROS, move |cx| {
        passos += 1;
        let vezes: f32 = if passos <= QUADROS / 2 {
            0.985
        } else {
            1.0 / 0.985
        };
        cx.update(|cx| {
            visor.update(cx, |visor, cx| {
                let zoom = visor.zoom().expect("a imagem já abriu");
                visor.trocar_zoom(zoom * vezes, cx);
            });
        });
    });
}

fn comparar_com_o_original() {
    let (largura, altura) = (6000, 4000);
    let dados = gravada(largura, altura, ImageFormat::Png);
    let mut cx = sem_janela();
    preparar(&mut cx, ColorMode::Light);
    let (visor, janela) = abrir_visor(&mut cx, altura as f32 / largura as f32, move || {
        load_from_memory(&dados).ok()
    });
    cx.run_until_parked();
    mudar(&mut cx, &visor, |visor, cx| visor.trocar_zoom(1.0, cx));
    for passo in [(0.0, 0.0), (-333.5, -120.0), (781.0, 402.5)] {
        let meio = point(px(JANELA.0 / 2.0), px(JANELA.1 / 2.0));
        rolar(&mut cx, janela, meio, point(px(passo.0), px(passo.1)));
        cx.run_until_parked();
        let canto = PontoDaImagem { x: 0.0, y: 0.0 };
        let origem = cx.update(|cx| visor.read(cx).na_tela(canto));
        let origem = origem.expect("o visor já foi desenhado") * -2.0;
        let retrato = cx
            .capture_screenshot(janela)
            .expect("a placa de vídeo desenha");
        let inicio = (f32::from(origem.x) as u32, f32::from(origem.y) as u32);
        println!("{}", diferenca(&retrato, inicio));
    }
}

fn diferenca(retrato: &RgbaImage, (coluna, linha): (u32, u32)) -> String {
    let (mut conferidos, mut diferentes, mut maior) = (0_u32, 0_u32, 0_u8);
    for (x, y, Rgba([vermelho, verde, azul, _])) in retrato.enumerate_pixels() {
        let nas_pontas = |lugar: u32, total: u32| lugar < CANTO || lugar >= total - CANTO;
        if nas_pontas(x, retrato.width()) && nas_pontas(y, retrato.height()) {
            continue;
        }
        let Rgb(certo) = ponto(coluna + x, linha + y);
        let desvio = [*vermelho, *verde, *azul]
            .into_iter()
            .zip(certo)
            .map(|(um, outro)| um.abs_diff(outro))
            .max()
            .unwrap_or_default();
        conferidos += 1;
        diferentes += u32::from(desvio > 0);
        maior = maior.max(desvio);
    }
    format!(
        "tamanho real a partir de ({coluna}, {linha}): {diferentes} de {conferidos} pontos \
         diferentes do original, maior desvio {maior}"
    )
}

fn faixa_translucida(x: u32, _: u32) -> Rgba<u8> {
    let [vermelho, verde, azul] = COR_DA_FAIXA;
    match x / FAIXA % 3 {
        0 => Rgba([vermelho, verde, azul, u8::MAX]),
        1 => Rgba([vermelho, verde, azul, 128]),
        _ => Rgba([0; 4]),
    }
}

fn conferir_transparencia() {
    let (largura, altura) = (6000, 4000);
    let mut cx = sem_janela();
    preparar(&mut cx, ColorMode::Light);
    let (visor, janela) = abrir_visor(&mut cx, altura as f32 / largura as f32, move || {
        Some(RgbaImage::from_fn(largura, altura, faixa_translucida).into())
    });
    cx.run_until_parked();
    for zoom in [None, Some(0.55), Some(1.0), Some(2.6)] {
        if let Some(zoom) = zoom {
            mudar(&mut cx, &visor, |visor, cx| visor.trocar_zoom(zoom, cx));
        }
        let retrato = cx
            .capture_screenshot(janela)
            .expect("a placa de vídeo desenha");
        println!("{}", mistura(&retrato, zoom));
    }
}

fn mistura(retrato: &RgbaImage, zoom: Option<f32>) -> String {
    let linha = retrato.height() / 2;
    let pontos: Vec<_> = (0..retrato.width())
        .map(|x| retrato.get_pixel(x, linha).0)
        .collect();
    let fundo = pontos
        .iter()
        .max_by_key(|ponto| ponto[2])
        .expect("há pontos");
    let fora = |ponto: &[u8; 4]| {
        let quanto = f32::from(fundo[2] - ponto[2]) / f32::from(fundo[2] - COR_DA_FAIXA[2]);
        (0..3)
            .map(|canal| {
                let (de, ate) = (f32::from(fundo[canal]), f32::from(COR_DA_FAIXA[canal]));
                (f32::from(ponto[canal]) - de - (ate - de) * quanto).abs()
            })
            .fold(0.0, f32::max)
    };
    let maior = pontos.iter().map(fora).fold(0.0, f32::max);
    let translucido = pontos
        .iter()
        .map(|ponto| ponto[2])
        .filter(|azul| azul.abs_diff(u8::midpoint(fundo[2], COR_DA_FAIXA[2])) < 24);
    let mut tons: Vec<_> = translucido.collect();
    tons.sort_unstable();
    let tom = tons.get(tons.len() / 2);
    format!(
        "transparência em {zoom:?}: maior desvio da mistura {maior:.1}, azul no meio-tom {tom:?}"
    )
}
