use std::path::{Path, PathBuf};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, ExternalPaths, FileDropEvent, HeadlessAppContext,
    InputEvent, IntoElement, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Render, Styled, Window, div, point, px, size,
};
use image::{Rgba, RgbaImage, imageops};
use rookery_tokens::{Brand, ColorMode, duration, height, space};
use rookery_ui::{Backdrop, Motion, Stage, init, set_motion};

use crate::files::{save_gif, save_image};
use crate::motions::{Demo, HEIGHT, SCENES, Scene, WIDTH};
use crate::{MODES, headless_context};

const MARGIN: f32 = 12.0;
const REST: u32 = 60;
const WIDTH_WITH_SIDEBAR: f32 = 820.0;
const GAP: u32 = 8;
const EXTRA: u32 = 6;
const PARTIAL_CLIPS: [&str; 3] = ["04-farejar-busca", "22-murmurio-fim", "28-poleiro-saida"];
const KEPT_AS_STRIP: [&str; 1] = ["14-desdobrar-saida"];
const STRIP_BACKGROUND: Rgba<u8> = Rgba([128, 128, 128, 255]);

struct Camera<'a> {
    cx: &'a mut HeadlessAppContext,
    window: AnyWindowHandle,
    actor: Entity<Demo>,
}

impl Camera<'_> {
    fn send(&mut self, event: impl InputEvent) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_event(event.to_platform_input(), cx);
            })
            .expect("a janela sem tela está aberta");
        self.cx.run_until_parked();
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.send(MouseMoveEvent {
            position: point(px(x), px(y)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
    }

    pub fn press(&mut self, x: f32, y: f32) {
        self.send(MouseDownEvent {
            position: point(px(x), px(y)),
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        });
    }

    pub fn release(&mut self, x: f32, y: f32) {
        self.send(MouseUpEvent {
            position: point(px(x), px(y)),
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
        });
    }

    pub fn press_again(&mut self, x: f32, y: f32) {
        self.send(MouseDownEvent {
            position: point(px(x), px(y)),
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
    }

    pub fn drag(&mut self, x: f32, y: f32) {
        self.send(MouseMoveEvent {
            position: point(px(x), px(y)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        });
    }

    pub fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            let key = Keystroke {
                modifiers: Modifiers::default(),
                key: ch.to_string(),
                key_char: Some(ch.to_string()),
            };
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.dispatch_keystroke(key, cx);
                })
                .expect("a janela sem tela está aberta");
            self.cx.run_until_parked();
        }
    }

    pub fn repeat(&mut self) {
        let actor = self.actor.clone();
        self.cx
            .update_window(self.window, |_, window, cx| {
                actor.update(cx, |actor, cx| actor.repeat(window, cx));
            })
            .expect("a janela sem tela está aberta");
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
        self.press(x, y);
        self.release(x, y);
    }

    pub fn wait(&mut self, beats: u32) {
        for _ in 0..beats {
            self.cx.advance_clock(duration::BEAT);
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.simulate_next_frame(cx);
                })
                .expect("a janela sem tela está aberta");
            self.cx.run_until_parked();
        }
    }

    fn capture(&mut self) -> RgbaImage {
        self.cx
            .capture_screenshot(self.window)
            .expect("a placa de vídeo desenha")
    }
}

fn stitch(frames: &[RgbaImage]) -> RgbaImage {
    let width = frames.iter().map(|frame| frame.width() + GAP).sum::<u32>() + GAP;
    let height = frames.iter().map(RgbaImage::height).max().unwrap_or(0) + 2 * GAP;
    let mut strip = RgbaImage::from_pixel(width, height, STRIP_BACKGROUND);
    let mut x = GAP;
    for frame in frames {
        imageops::replace(&mut strip, frame, i64::from(x), i64::from(GAP));
        x += frame.width() + GAP;
    }
    strip
}

fn prepare(cx: &mut HeadlessAppContext, scene: &'static Scene) -> (AnyWindowHandle, Entity<Demo>) {
    let mut actor = None;
    let width = if scene.name == "Asa" {
        WIDTH_WITH_SIDEBAR
    } else {
        WIDTH + 2.0 * MARGIN
    };
    let window_size = size(px(width), px(HEIGHT + 2.0 * MARGIN));
    let window = cx
        .open_window(window_size, |window, cx| {
            window.activate_window();
            let demo = cx.new(|cx| Demo::new(scene, window, cx));
            actor = Some(demo.clone());
            let sheet = cx.new(|_| Sheet { demo });
            cx.new(|cx| Stage::new(sheet, window, cx))
        })
        .expect("a janela sem tela abre");
    cx.run_until_parked();
    (window.into(), actor.expect("a cena foi montada"))
}

struct Sheet {
    demo: Entity<Demo>,
}

impl Render for Sheet {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .p(px(MARGIN))
            .child(Backdrop::new(|theme| theme.background.panel))
            .child(self.demo.clone())
    }
}

fn film(
    cx: &mut HeadlessAppContext,
    clip: &MotionClip,
    mode: ColorMode,
    beats: impl IntoIterator<Item = u32>,
) -> Vec<RgbaImage> {
    let scene = SCENES
        .iter()
        .find(|scene| scene.name == clip.scene)
        .expect("a cena está na galeria");
    cx.update(|cx| {
        init(cx, Brand::NEUTRAL, mode).expect("as fontes vêm no pacote");
        set_motion(cx, Motion::Full);
    });
    let (window, actor) = prepare(cx, scene);
    let mut camera = Camera { cx, window, actor };
    camera.wait(REST);
    (clip.act)(&mut camera);
    let mut elapsed = 0;
    let frames = beats
        .into_iter()
        .map(|beat| {
            camera.wait(beat - elapsed);
            elapsed = beat;
            camera.capture()
        })
        .collect();
    camera.release(1.0, 1.0);
    cx.update(|cx| {
        cx.windows().into_iter().for_each(|window| {
            let _already_closed = window.update(cx, |_, window, _| window.remove_window());
        })
    });
    frames
}

fn record_strip(clip: &MotionClip, folder: &Path) {
    let mut cx = headless_context();
    for (mode, suffix) in MODES {
        let frames = film(&mut cx, clip, mode, clip.beats.iter().copied());
        stitch(&frames)
            .save(folder.join(format!("{}-{suffix}.png", clip.file)))
            .expect("a pasta temporária aceita escrita");
    }
}

fn stage_only(frame: &RgbaImage) -> RgbaImage {
    let scale = frame.height() as f32 / (HEIGHT + 2.0 * MARGIN);
    let to_pixels = |length: f32| (length * scale) as u32;
    let height = HEIGHT - height::CONTROL - space::S8;
    imageops::crop_imm(
        frame,
        to_pixels(MARGIN),
        to_pixels(MARGIN),
        to_pixels(WIDTH),
        to_pixels(height),
    )
    .to_image()
}

pub(crate) fn animate(folder: &Path) {
    std::fs::create_dir_all(folder).expect("a pasta das imagens aceita escrita");
    let only = std::env::var("STRIP").unwrap_or_default();
    let whole_clips = CLIPS
        .iter()
        .filter(|clip| !PARTIAL_CLIPS.contains(&clip.file) && clip.file.contains(&only));
    for clip in whole_clips {
        let last = clip.beats.last().copied().unwrap_or_default();
        let still = clip.beats[clip.beats.len() / 2];
        let mut cx = headless_context();
        for (mode, suffix) in MODES {
            let frames: Vec<RgbaImage> = film(&mut cx, clip, mode, 0..=last + EXTRA)
                .iter()
                .map(stage_only)
                .collect();
            let name = format!("{}-{suffix}", clip.file);
            if KEPT_AS_STRIP.contains(&clip.file) {
                let selected = clip.beats.iter().map(|beat| *beat as usize);
                let strip: Vec<_> = selected.map(|beat| frames[beat].clone()).collect();
                save_image(&stitch(&strip), folder, &name);
            } else {
                save_image(&frames[still as usize], folder, &name);
            }
            save_gif(&frames, &folder.join(format!("{name}.gif")));
        }
    }
}

pub(crate) fn take_strips(folder: &Path) {
    let folder = folder.join("tiras");
    std::fs::create_dir_all(&folder).expect("a pasta temporária aceita escrita");
    let only = std::env::var("STRIP").unwrap_or_default();
    for clip in CLIPS {
        if clip.file.contains(&only) {
            record_strip(clip, &folder);
        }
    }
}

struct MotionClip {
    scene: &'static str,
    file: &'static str,
    act: fn(&mut Camera),
    beats: &'static [u32],
}

const fn clip(
    scene: &'static str,
    file: &'static str,
    act: fn(&mut Camera),
    beats: &'static [u32],
) -> MotionClip {
    MotionClip {
        scene,
        file,
        act,
        beats,
    }
}

fn repeat(camera: &mut Camera) {
    camera.repeat();
}

fn nothing(_: &mut Camera) {}

fn drag_selected(camera: &mut Camera) {
    camera.move_to(60.0, 60.0);
    camera.press(60.0, 60.0);
    camera.drag(66.0, 62.0);
    camera.drag(180.0, 120.0);
}

fn drag_file(camera: &mut Camera) {
    let position = point(px(170.0), px(100.0));
    let paths = ExternalPaths([PathBuf::from("gralha.png")].into_iter().collect());
    camera.send(FileDropEvent::Entered { position, paths });
    camera.send(FileDropEvent::Pending { position });
}

const CLIPS: &[MotionClip] = &[
    clip(
        "Varredura",
        "01-varredura",
        |camera| {
            camera.move_to(104.0, 86.0);
            camera.move_to(114.0, 86.0);
        },
        &[0, 1, 3, 5, 9],
    ),
    clip("Rastro", "02-rastro", repeat, &[0, 3, 6, 9, 12, 14]),
    clip("Chegada", "03-chegada", repeat, &[1, 14, 20, 26, 34, 50]),
    clip(
        "Farejar",
        "04-farejar-busca",
        |camera| {
            camera.click(334.0, 38.0);
            camera.wait(12);
            camera.click(150.0, 38.0);
            camera.type_text("ave azul");
            camera.wait(9);
        },
        &[0, 4, 8, 12, 16, 22],
    ),
    clip("Farejar", "04-farejar", repeat, &[0, 3, 7, 14, 26]),
    clip(
        "Desfiar",
        "05-desfiar",
        repeat,
        &[0, 12, 18, 23, 28, 33, 40],
    ),
    clip("Voo medido", "06-voo-medido", repeat, &[0, 3, 7, 12, 18]),
    clip("Anoitecer", "07-anoitecer", repeat, &[0, 8, 14, 18, 24, 36]),
    clip("Asa", "08-asa", repeat, &[0, 2, 4, 6, 10]),
    clip("Tecer", "09-tecer", repeat, &[1, 5, 10, 16, 21, 26, 32]),
    clip("Fio", "10-fio", repeat, &[2, 8, 12, 16, 25]),
    clip("Arco", "11-arco", repeat, &[2, 8, 16, 28, 44, 64]),
    clip("Abertura", "12-abertura", repeat, &[2, 20, 28, 36, 44, 64]),
    clip(
        "Bicada",
        "13-bicada",
        |camera| {
            camera.move_to(150.0, 72.0);
            camera.wait(12);
            camera.press(150.0, 72.0);
        },
        &[0, 1, 2, 4, 7, 13],
    ),
    clip(
        "Desdobrar",
        "14-desdobrar",
        |camera| camera.click(60.0, 30.0),
        &[0, 1, 3, 5, 8, 16],
    ),
    clip(
        "Desdobrar",
        "14-desdobrar-saida",
        |camera| {
            camera.click(60.0, 30.0);
            camera.wait(24);
            camera.move_to(90.0, 90.0);
            camera.wait(12);
            camera.click(330.0, 240.0);
        },
        &[0, 1, 2, 3, 4, 9],
    ),
    clip("Brilho", "15-brilho", repeat, &[0, 4, 7, 12, 18, 25]),
    clip(
        "Eco",
        "16-eco",
        |camera| camera.click(184.0, 80.0),
        &[0, 3, 6, 10, 16, 25],
    ),
    clip("Pouso", "17-pouso", repeat, &[0, 2, 4, 7, 14]),
    clip("Alerta", "18-alerta", repeat, &[0, 2, 4, 7, 14]),
    clip("Ninho", "19-ninho", drag_file, &[0, 2, 5, 14]),
    clip(
        "Migração",
        "20-migracao",
        repeat,
        &[0, 8, 14, 20, 28, 37, 44],
    ),
    clip("Revoada", "21-revoada", repeat, &[0, 6, 12, 18, 24, 30, 36]),
    clip(
        "Murmúrio",
        "22-murmurio",
        |camera| {
            camera.wait(20);
        },
        &[0, 14, 28, 42, 60],
    ),
    clip(
        "Murmúrio",
        "22-murmurio-fim",
        |camera| {
            camera.wait(40);
            camera.repeat();
        },
        &[0, 2, 5, 9, 25],
    ),
    clip("Salto", "23-salto", repeat, &[0, 2, 4, 7, 10, 14]),
    clip("Ramo", "24-ramo", repeat, &[1, 2, 4, 6, 9, 14]),
    clip("Formação", "25-formacao", repeat, &[0, 2, 5, 8, 14, 26]),
    clip(
        "Mergulho",
        "26-mergulho",
        |camera| {
            camera.click(60.0, 60.0);
            camera.press_again(60.0, 60.0);
        },
        &[0, 2, 4, 7, 12],
    ),
    clip("Bando", "27-bando", drag_selected, &[0, 2, 5, 9, 13, 24]),
    clip("Poleiro", "28-poleiro", repeat, &[0, 2, 4, 6, 10]),
    clip(
        "Poleiro",
        "28-poleiro-saida",
        |camera| {
            camera.repeat();
            camera.wait(12);
            camera.repeat();
        },
        &[0, 4, 7, 9, 11],
    ),
    clip("Ninhada", "29-ninhada", repeat, &[1, 3, 5, 8, 15]),
    clip(
        "Respirar",
        "30-respirar",
        |camera| camera.wait(24),
        &[34, 38, 42, 46, 52],
    ),
    clip("Canto", "31-canto", |camera| camera.wait(12), &[0, 3, 6, 9]),
    clip("Trinado", "32-trinado", nothing, &[4, 12, 20, 32, 40, 68]),
];
