use std::fs;
use std::io::Cursor;
use std::process::Command;
use std::time::{Duration, Instant};

use gpui::{AppContext, Bounds, Entity, HeadlessAppContext, Pixels, Point, point, px, size};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, load_from_memory};
use rookery_tokens::{Brand, ColorMode, neutral};
use rookery_ui::{ImagePoint, ImageViewer, Motion, Photo, init, set_motion};

use crate::image_page::ImagePage;
use crate::stopwatch::{Probe, memory};
use crate::{Background, MODES, TIME_VIEWER_FLAG, headless_context};

pub(crate) const ZOOMS: [(&str, Option<f32>); 2] = [("visor", None), ("visor-de-perto", Some(1.0))];
const SCREEN: (f32, f32) = (672.0, 480.0);
const WINDOW: (f32, f32) = (1280.0, 800.0);
const PHOTO: &str = "ROOKERY_FOTO";
const PHOTO_PATH: &str = "ROOKERY_CAMINHO_DA_FOTO";

struct PhotoFile {
    name: &'static str,
    width: u32,
    height: u32,
}

const PHOTOS: [PhotoFile; 2] = [
    PhotoFile {
        name: "24 milhões de pontos",
        width: 6000,
        height: 4000,
    },
    PhotoFile {
        name: "108 milhões de pontos",
        width: 18_000,
        height: 6000,
    },
];
const FRAMES: usize = 240;
const CORNER: u32 = 16;
const EVICTION_DELAY: Duration = Duration::from_secs(3);
const BAND_COLOR: [u8; 3] = [240, 120, 60];
const BAND_WIDTH: u32 = 90;

pub(crate) fn capture(zoom: Option<f32>) -> Vec<(RgbaImage, &'static str)> {
    let mut cx = headless_context();
    MODES
        .into_iter()
        .map(|(mode, suffix)| {
            prepare(&mut cx, mode);
            let mut kept = None;
            let window = cx
                .open_window(size(px(SCREEN.0), px(SCREEN.1)), |_, cx| {
                    let image_page = cx.new(ImagePage::new);
                    kept = Some(image_page.clone());
                    cx.new(|_| Background {
                        content: image_page.into(),
                    })
                })
                .expect("a janela sem tela abre");
            cx.run_until_parked();
            if let (Some(zoom), Some(image_page)) = (zoom, kept) {
                cx.update(|cx| {
                    let viewer = image_page.read(cx).viewer.clone();
                    viewer.update(cx, |viewer, cx| viewer.set_zoom(zoom, cx));
                });
                cx.run_until_parked();
            }
            let snapshot = cx
                .capture_screenshot(window.into())
                .expect("a placa de vídeo desenha");
            (snapshot, suffix)
        })
        .collect()
}

fn prepare(cx: &mut HeadlessAppContext, mode: ColorMode) {
    cx.update(|cx| {
        init(cx, Brand::NEUTRAL, mode).expect("as fontes vêm no pacote");
        set_motion(cx, Motion::Reduced);
    });
}

fn pixel(x: u32, y: u32) -> Rgb<u8> {
    Rgb([x as u8, y as u8, (x / 256 + y / 256 * 16) as u8])
}

fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    RgbImage::from_fn(width, height, pixel)
        .write_to(&mut data, format)
        .expect("a imagem é gravada na memória");
    data.into_inner()
}

fn open_viewer(
    cx: &mut HeadlessAppContext,
    ratio: f32,
    open: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static,
) -> (Entity<ImageViewer>, gpui::AnyWindowHandle) {
    let mut kept = None;
    let window = cx
        .open_window(size(px(WINDOW.0), px(WINDOW.1)), |window, cx| {
            window.activate_window();
            let viewer = cx.new(|cx| {
                let mut viewer = ImageViewer::new(cx);
                let photo = Photo::new("prova", neutral::N300, Bounds::default(), ratio);
                viewer.show(photo, open, cx);
                viewer
            });
            kept = Some(viewer.clone());
            cx.new(|_| Background {
                content: viewer.into(),
            })
        })
        .expect("a janela sem tela abre");
    (kept.expect("o visor foi montado"), window.into())
}

fn change(
    cx: &mut HeadlessAppContext,
    viewer: &Entity<ImageViewer>,
    change: impl FnOnce(&mut ImageViewer, &mut gpui::Context<ImageViewer>),
) -> f64 {
    let start = Instant::now();
    cx.update(|cx| viewer.update(cx, change));
    cx.run_until_parked();
    start.elapsed().as_secs_f64() * 1000.0
}

fn in_megabytes() -> f64 {
    memory().unwrap_or_default()
}

pub(crate) fn run_timings() {
    if let Ok(which) = std::env::var(PHOTO) {
        let which: usize = which.parse().expect("a foto é um número");
        return measure(&PHOTOS[which]);
    }
    compare_with_original();
    check_transparency();
    let folder = tempfile::tempdir().expect("a pasta temporária aceita escrita");
    let program = std::env::current_exe().expect("o programa sabe onde está");
    for (which, photo) in PHOTOS.iter().enumerate() {
        let path = folder.path().join(format!("{which}.jpg"));
        let data = encoded(photo.width, photo.height, ImageFormat::Jpeg);
        fs::write(&path, data).expect("a pasta temporária aceita escrita");
        let output = Command::new(&program)
            .arg(TIME_VIEWER_FLAG)
            .env(PHOTO, which.to_string())
            .env(PHOTO_PATH, &path)
            .status();
        assert!(
            output.is_ok_and(|output| output.success()),
            "{}",
            photo.name
        );
    }
}

fn measure(photo: &PhotoFile) {
    let name = photo.name;
    let path = std::env::var(PHOTO_PATH).expect("quem chama diz onde está a foto");
    let mut cx = headless_context();
    prepare(&mut cx, ColorMode::Light);
    let ratio = photo.height as f32 / photo.width as f32;
    let (viewer, window) = open_viewer(&mut cx, ratio, move || image::open(&path).ok());
    println!("{name}: {:.1} MB antes de abrir", in_megabytes());
    let open_ms = change(&mut cx, &viewer, |_, cx| cx.notify());
    println!(
        "{name}: abre em {open_ms:.0} ms, {:.1} MB com a imagem inteira na tela",
        in_megabytes()
    );
    cx.advance_clock(EVICTION_DELAY);
    cx.run_until_parked();
    println!("{name}: {:.1} MB com a imagem parada", in_megabytes());
    let sharp_ms = change(&mut cx, &viewer, |viewer, cx| viewer.set_zoom(1.0, cx));
    println!(
        "{name}: nítida em {sharp_ms:.0} ms, {:.1} MB no tamanho real",
        in_megabytes()
    );
    let mut probe = Probe {
        cx: &mut cx,
        window,
    };
    drag(&mut probe, &format!("{name}: arrastando"));
    println!("{name}: {:.1} MB depois de arrastar", in_megabytes());
    zoom_repeatedly(&mut probe, &viewer, &format!("{name}: aproximando"));
    change(&mut cx, &viewer, ImageViewer::fit);
    cx.advance_clock(EVICTION_DELAY);
    cx.run_until_parked();
    println!("{name}: {:.1} MB de volta à imagem inteira", in_megabytes());
}

fn drag(probe: &mut Probe, name: &str) {
    let window = probe.window;
    let middle = point(px(WINDOW.0 / 2.0), px(WINDOW.1 / 2.0));
    let mut steps = 0_usize;
    probe.measure_while_changing(name, FRAMES, move |cx| {
        steps += 1;
        let direction = if steps <= FRAMES / 2 { -1.0 } else { 1.0 };
        scroll(
            cx,
            window,
            middle,
            point(px(24.0 * direction), px(9.0 * direction)),
        );
    });
}

fn scroll(
    cx: &mut HeadlessAppContext,
    window: gpui::AnyWindowHandle,
    position: Point<Pixels>,
    step: Point<Pixels>,
) {
    let event = gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(step),
        ..gpui::ScrollEvent::default()
    };
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
    })
    .expect("a janela sem tela está aberta");
}

fn zoom_repeatedly(probe: &mut Probe, viewer: &Entity<ImageViewer>, name: &str) {
    let viewer = viewer.clone();
    let mut steps = 0_usize;
    probe.measure_while_changing(name, FRAMES, move |cx| {
        steps += 1;
        let factor: f32 = if steps <= FRAMES / 2 {
            0.985
        } else {
            1.0 / 0.985
        };
        cx.update(|cx| {
            viewer.update(cx, |viewer, cx| {
                let zoom = viewer.zoom().expect("a imagem já abriu");
                viewer.set_zoom(zoom * factor, cx);
            });
        });
    });
}

fn compare_with_original() {
    let (width, height) = (6000, 4000);
    let data = encoded(width, height, ImageFormat::Png);
    let mut cx = headless_context();
    prepare(&mut cx, ColorMode::Light);
    let (viewer, window) = open_viewer(&mut cx, height as f32 / width as f32, move || {
        load_from_memory(&data).ok()
    });
    cx.run_until_parked();
    change(&mut cx, &viewer, |viewer, cx| viewer.set_zoom(1.0, cx));
    for step in [(0.0, 0.0), (-333.5, -120.0), (781.0, 402.5)] {
        let middle = point(px(WINDOW.0 / 2.0), px(WINDOW.1 / 2.0));
        scroll(&mut cx, window, middle, point(px(step.0), px(step.1)));
        cx.run_until_parked();
        let corner = ImagePoint { x: 0.0, y: 0.0 };
        let origin = cx.update(|cx| viewer.read(cx).on_screen(corner));
        let origin = origin.expect("o visor já foi desenhado") * -2.0;
        let snapshot = cx
            .capture_screenshot(window)
            .expect("a placa de vídeo desenha");
        let start = (f32::from(origin.x) as u32, f32::from(origin.y) as u32);
        println!("{}", difference(&snapshot, start));
    }
}

fn difference(snapshot: &RgbaImage, (column, row): (u32, u32)) -> String {
    let (mut checked_count, mut different, mut largest) = (0_u32, 0_u32, 0_u8);
    for (x, y, Rgba([red, green, blue, _])) in snapshot.enumerate_pixels() {
        let at_ends = |place: u32, total: u32| place < CORNER || place >= total - CORNER;
        if at_ends(x, snapshot.width()) && at_ends(y, snapshot.height()) {
            continue;
        }
        let Rgb(expected) = pixel(column + x, row + y);
        let deviation = [*red, *green, *blue]
            .into_iter()
            .zip(expected)
            .map(|(one, other)| one.abs_diff(other))
            .max()
            .unwrap_or_default();
        checked_count += 1;
        different += u32::from(deviation > 0);
        largest = largest.max(deviation);
    }
    format!(
        "tamanho real a partir de ({column}, {row}): {different} de {checked_count} pontos \
         diferentes do original, maior desvio {largest}"
    )
}

fn translucent_bands(x: u32, _: u32) -> Rgba<u8> {
    let [red, green, blue] = BAND_COLOR;
    match x / BAND_WIDTH % 3 {
        0 => Rgba([red, green, blue, u8::MAX]),
        1 => Rgba([red, green, blue, 128]),
        _ => Rgba([0; 4]),
    }
}

fn check_transparency() {
    let (width, height) = (6000, 4000);
    let mut cx = headless_context();
    prepare(&mut cx, ColorMode::Light);
    let (viewer, window) = open_viewer(&mut cx, height as f32 / width as f32, move || {
        Some(RgbaImage::from_fn(width, height, translucent_bands).into())
    });
    cx.run_until_parked();
    for zoom in [None, Some(0.55), Some(1.0), Some(2.6)] {
        if let Some(zoom) = zoom {
            change(&mut cx, &viewer, |viewer, cx| viewer.set_zoom(zoom, cx));
        }
        let snapshot = cx
            .capture_screenshot(window)
            .expect("a placa de vídeo desenha");
        println!("{}", blend(&snapshot, zoom));
    }
}

fn blend(snapshot: &RgbaImage, zoom: Option<f32>) -> String {
    let row = snapshot.height() / 2;
    let pixels: Vec<_> = (0..snapshot.width())
        .map(|x| snapshot.get_pixel(x, row).0)
        .collect();
    let background = pixels
        .iter()
        .max_by_key(|pixel| pixel[2])
        .expect("há pontos");
    let off_by = |pixel: &[u8; 4]| {
        let amount = f32::from(background[2] - pixel[2]) / f32::from(background[2] - BAND_COLOR[2]);
        (0..3)
            .map(|channel| {
                let (from, to) = (
                    f32::from(background[channel]),
                    f32::from(BAND_COLOR[channel]),
                );
                (f32::from(pixel[channel]) - from - (to - from) * amount).abs()
            })
            .fold(0.0, f32::max)
    };
    let largest = pixels.iter().map(off_by).fold(0.0, f32::max);
    let translucent = pixels
        .iter()
        .map(|pixel| pixel[2])
        .filter(|blue| blue.abs_diff(u8::midpoint(background[2], BAND_COLOR[2])) < 24);
    let mut tones: Vec<_> = translucent.collect();
    tones.sort_unstable();
    let tone = tones.get(tones.len() / 2);
    format!(
        "transparência em {zoom:?}: maior desvio da mistura {largest:.1}, azul no meio-tom {tone:?}"
    )
}
