use std::path::{Path, PathBuf};

use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, ExternalPaths, FileDropEvent, HeadlessAppContext,
    InputEvent, IntoElement, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Render, Styled, Window, div, point, px, size,
};
use image::{Rgba, RgbaImage, imageops};
use rookery_tokens::{Brand, ColorMode, duration, height, space};
use rookery_ui::{Chao, Movimento, Palco, iniciar, trocar_movimento};

use crate::files::{em_gif, em_imagem};
use crate::motions::{ALTURA, CENAS, Cena, Demonstracao, LARGURA};
use crate::{NOMES, sem_janela};

const MARGEM: f32 = 12.0;
const DESCANSO: u32 = 60;
const LARGURA_COM_LATERAL: f32 = 820.0;
const VAO: u32 = 8;
const SOBRA: u32 = 6;
const PARTES: [&str; 3] = ["04-farejar-busca", "22-murmurio-fim", "28-poleiro-saida"];
const GUARDADAS_EM_TIRA: [&str; 1] = ["14-desdobrar-saida"];
const FUNDO_DA_TIRA: Rgba<u8> = Rgba([128, 128, 128, 255]);

struct Camera<'a> {
    cx: &'a mut HeadlessAppContext,
    janela: AnyWindowHandle,
    ator: Entity<Demonstracao>,
}

impl Camera<'_> {
    fn enviar(&mut self, evento: impl InputEvent) {
        self.cx
            .update_window(self.janela, |_, janela, cx| {
                janela.dispatch_event(evento.to_platform_input(), cx);
            })
            .expect("a janela sem tela está aberta");
        self.cx.run_until_parked();
    }

    pub fn mover(&mut self, x: f32, y: f32) {
        self.enviar(MouseMoveEvent {
            position: point(px(x), px(y)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
    }

    pub fn apertar(&mut self, x: f32, y: f32) {
        self.enviar(MouseDownEvent {
            position: point(px(x), px(y)),
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        });
    }

    pub fn soltar(&mut self, x: f32, y: f32) {
        self.enviar(MouseUpEvent {
            position: point(px(x), px(y)),
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
        });
    }

    pub fn apertar_de_novo(&mut self, x: f32, y: f32) {
        self.enviar(MouseDownEvent {
            position: point(px(x), px(y)),
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 2,
            first_mouse: false,
        });
    }

    pub fn arrastar(&mut self, x: f32, y: f32) {
        self.enviar(MouseMoveEvent {
            position: point(px(x), px(y)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        });
    }

    pub fn escrever(&mut self, texto: &str) {
        for letra in texto.chars() {
            let tecla = Keystroke {
                modifiers: Modifiers::default(),
                key: letra.to_string(),
                key_char: Some(letra.to_string()),
            };
            self.cx
                .update_window(self.janela, |_, janela, cx| {
                    janela.dispatch_keystroke(tecla, cx);
                })
                .expect("a janela sem tela está aberta");
            self.cx.run_until_parked();
        }
    }

    pub fn repetir(&mut self) {
        let ator = self.ator.clone();
        self.cx
            .update_window(self.janela, |_, janela, cx| {
                ator.update(cx, |ator, cx| ator.repetir(janela, cx));
            })
            .expect("a janela sem tela está aberta");
        self.cx.run_until_parked();
    }

    pub fn clicar(&mut self, x: f32, y: f32) {
        self.mover(x, y);
        self.apertar(x, y);
        self.soltar(x, y);
    }

    pub fn passar(&mut self, batidas: u32) {
        for _ in 0..batidas {
            self.cx.advance_clock(duration::BEAT);
            self.cx
                .update_window(self.janela, |_, janela, cx| {
                    janela.simulate_next_frame(cx);
                })
                .expect("a janela sem tela está aberta");
            self.cx.run_until_parked();
        }
    }

    fn fotografar(&mut self) -> RgbaImage {
        self.cx
            .capture_screenshot(self.janela)
            .expect("a placa de vídeo desenha")
    }
}

fn colar(quadros: &[RgbaImage]) -> RgbaImage {
    let largura = quadros
        .iter()
        .map(|quadro| quadro.width() + VAO)
        .sum::<u32>()
        + VAO;
    let altura = quadros.iter().map(RgbaImage::height).max().unwrap_or(0) + 2 * VAO;
    let mut tira = RgbaImage::from_pixel(largura, altura, FUNDO_DA_TIRA);
    let mut x = VAO;
    for quadro in quadros {
        imageops::replace(&mut tira, quadro, i64::from(x), i64::from(VAO));
        x += quadro.width() + VAO;
    }
    tira
}

fn preparar(
    cx: &mut HeadlessAppContext,
    cena: &'static Cena,
) -> (AnyWindowHandle, Entity<Demonstracao>) {
    let mut ator = None;
    let largura = if cena.nome == "Asa" {
        LARGURA_COM_LATERAL
    } else {
        LARGURA + 2.0 * MARGEM
    };
    let tamanho = size(px(largura), px(ALTURA + 2.0 * MARGEM));
    let janela = cx
        .open_window(tamanho, |janela, cx| {
            janela.activate_window();
            let demonstracao = cx.new(|cx| Demonstracao::nova(cena, janela, cx));
            ator = Some(demonstracao.clone());
            let folha = cx.new(|_| Folha { demonstracao });
            cx.new(|cx| Palco::novo(folha, janela, cx))
        })
        .expect("a janela sem tela abre");
    cx.run_until_parked();
    (janela.into(), ator.expect("a cena foi montada"))
}

struct Folha {
    demonstracao: Entity<Demonstracao>,
}

impl Render for Folha {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .p(px(MARGEM))
            .child(Chao::novo(|tema| tema.background.panel))
            .child(self.demonstracao.clone())
    }
}

fn filmar(
    cx: &mut HeadlessAppContext,
    filme: &Filme,
    modo: ColorMode,
    batidas: impl IntoIterator<Item = u32>,
) -> Vec<RgbaImage> {
    let cena = CENAS
        .iter()
        .find(|cena| cena.nome == filme.cena)
        .expect("a cena está na galeria");
    cx.update(|cx| {
        iniciar(cx, Brand::NEUTRAL, modo).expect("as fontes vêm no pacote");
        trocar_movimento(cx, Movimento::Completo);
    });
    let (janela, ator) = preparar(cx, cena);
    let mut camera = Camera { cx, janela, ator };
    camera.passar(DESCANSO);
    (filme.agir)(&mut camera);
    let mut passadas = 0;
    let quadros = batidas
        .into_iter()
        .map(|batida| {
            camera.passar(batida - passadas);
            passadas = batida;
            camera.fotografar()
        })
        .collect();
    camera.soltar(1.0, 1.0);
    cx.update(|cx| {
        cx.windows().into_iter().for_each(|janela| {
            let _ja_fechou = janela.update(cx, |_, janela, _| janela.remove_window());
        })
    });
    quadros
}

fn gravar(filme: &Filme, pasta: &Path) {
    let mut cx = sem_janela();
    for (modo, sufixo) in NOMES {
        let quadros = filmar(&mut cx, filme, modo, filme.batidas.iter().copied());
        colar(&quadros)
            .save(pasta.join(format!("{}-{sufixo}.png", filme.arquivo)))
            .expect("a pasta temporária aceita escrita");
    }
}

fn so_o_palco(quadro: &RgbaImage) -> RgbaImage {
    let escala = quadro.height() as f32 / (ALTURA + 2.0 * MARGEM);
    let pontos = |medida: f32| (medida * escala) as u32;
    let altura = ALTURA - height::CONTROL - space::S8;
    imageops::crop_imm(
        quadro,
        pontos(MARGEM),
        pontos(MARGEM),
        pontos(LARGURA),
        pontos(altura),
    )
    .to_image()
}

pub(crate) fn animar(pasta: &Path) {
    std::fs::create_dir_all(pasta).expect("a pasta das imagens aceita escrita");
    let so = std::env::var("TIRA").unwrap_or_default();
    let inteiros = FILMES
        .iter()
        .filter(|filme| !PARTES.contains(&filme.arquivo) && filme.arquivo.contains(&so));
    for filme in inteiros {
        let ultima = filme.batidas.last().copied().unwrap_or_default();
        let parada = filme.batidas[filme.batidas.len() / 2];
        let mut cx = sem_janela();
        for (modo, sufixo) in NOMES {
            let quadros: Vec<RgbaImage> = filmar(&mut cx, filme, modo, 0..=ultima + SOBRA)
                .iter()
                .map(so_o_palco)
                .collect();
            let nome = format!("{}-{sufixo}", filme.arquivo);
            if GUARDADAS_EM_TIRA.contains(&filme.arquivo) {
                let escolhidos = filme.batidas.iter().map(|batida| *batida as usize);
                let tira: Vec<_> = escolhidos.map(|batida| quadros[batida].clone()).collect();
                em_imagem(&colar(&tira), pasta, &nome);
            } else {
                em_imagem(&quadros[parada as usize], pasta, &nome);
            }
            em_gif(&quadros, &pasta.join(format!("{nome}.gif")));
        }
    }
}

pub(crate) fn tirar(pasta: &Path) {
    let pasta = pasta.join("tiras");
    std::fs::create_dir_all(&pasta).expect("a pasta temporária aceita escrita");
    let so = std::env::var("TIRA").unwrap_or_default();
    for filme in FILMES {
        if filme.arquivo.contains(&so) {
            gravar(filme, &pasta);
        }
    }
}

struct Filme {
    cena: &'static str,
    arquivo: &'static str,
    agir: fn(&mut Camera),
    batidas: &'static [u32],
}

const fn filme(
    cena: &'static str,
    arquivo: &'static str,
    agir: fn(&mut Camera),
    batidas: &'static [u32],
) -> Filme {
    Filme {
        cena,
        arquivo,
        agir,
        batidas,
    }
}

fn repetir(camera: &mut Camera) {
    camera.repetir();
}

fn nada(_: &mut Camera) {}

fn arrastar_escolhidos(camera: &mut Camera) {
    camera.mover(60.0, 60.0);
    camera.apertar(60.0, 60.0);
    camera.arrastar(66.0, 62.0);
    camera.arrastar(180.0, 120.0);
}

fn arrastar_arquivo(camera: &mut Camera) {
    let position = point(px(170.0), px(100.0));
    let paths = ExternalPaths([PathBuf::from("gralha.png")].into_iter().collect());
    camera.enviar(FileDropEvent::Entered { position, paths });
    camera.enviar(FileDropEvent::Pending { position });
}

const FILMES: &[Filme] = &[
    filme(
        "Varredura",
        "01-varredura",
        |camera| {
            camera.mover(104.0, 86.0);
            camera.mover(114.0, 86.0);
        },
        &[0, 1, 3, 5, 9],
    ),
    filme("Rastro", "02-rastro", repetir, &[0, 3, 6, 9, 12, 14]),
    filme("Chegada", "03-chegada", repetir, &[1, 14, 20, 26, 34, 50]),
    filme(
        "Farejar",
        "04-farejar-busca",
        |camera| {
            camera.clicar(334.0, 38.0);
            camera.passar(12);
            camera.clicar(150.0, 38.0);
            camera.escrever("ave azul");
            camera.passar(9);
        },
        &[0, 4, 8, 12, 16, 22],
    ),
    filme("Farejar", "04-farejar", repetir, &[0, 3, 7, 14, 26]),
    filme(
        "Desfiar",
        "05-desfiar",
        repetir,
        &[0, 12, 18, 23, 28, 33, 40],
    ),
    filme("Voo medido", "06-voo-medido", repetir, &[0, 3, 7, 12, 18]),
    filme(
        "Anoitecer",
        "07-anoitecer",
        repetir,
        &[0, 8, 14, 18, 24, 36],
    ),
    filme("Asa", "08-asa", repetir, &[0, 2, 4, 6, 10]),
    filme("Tecer", "09-tecer", repetir, &[1, 5, 10, 16, 21, 26, 32]),
    filme("Fio", "10-fio", repetir, &[2, 8, 12, 16, 25]),
    filme("Arco", "11-arco", repetir, &[2, 8, 16, 28, 44, 64]),
    filme("Abertura", "12-abertura", repetir, &[2, 20, 28, 36, 44, 64]),
    filme(
        "Bicada",
        "13-bicada",
        |camera| {
            camera.mover(150.0, 72.0);
            camera.passar(12);
            camera.apertar(150.0, 72.0);
        },
        &[0, 1, 2, 4, 7, 13],
    ),
    filme(
        "Desdobrar",
        "14-desdobrar",
        |camera| camera.clicar(60.0, 30.0),
        &[0, 1, 3, 5, 8, 16],
    ),
    filme(
        "Desdobrar",
        "14-desdobrar-saida",
        |camera| {
            camera.clicar(60.0, 30.0);
            camera.passar(24);
            camera.mover(90.0, 90.0);
            camera.passar(12);
            camera.clicar(330.0, 240.0);
        },
        &[0, 1, 2, 3, 4, 9],
    ),
    filme("Brilho", "15-brilho", repetir, &[0, 4, 7, 12, 18, 25]),
    filme(
        "Eco",
        "16-eco",
        |camera| camera.clicar(184.0, 80.0),
        &[0, 3, 6, 10, 16, 25],
    ),
    filme("Pouso", "17-pouso", repetir, &[0, 2, 4, 7, 14]),
    filme("Alerta", "18-alerta", repetir, &[0, 2, 4, 7, 14]),
    filme("Ninho", "19-ninho", arrastar_arquivo, &[0, 2, 5, 14]),
    filme(
        "Migração",
        "20-migracao",
        repetir,
        &[0, 8, 14, 20, 28, 37, 44],
    ),
    filme(
        "Revoada",
        "21-revoada",
        repetir,
        &[0, 6, 12, 18, 24, 30, 36],
    ),
    filme(
        "Murmúrio",
        "22-murmurio",
        |camera| {
            camera.passar(20);
        },
        &[0, 14, 28, 42, 60],
    ),
    filme(
        "Murmúrio",
        "22-murmurio-fim",
        |camera| {
            camera.passar(40);
            camera.repetir();
        },
        &[0, 2, 5, 9, 25],
    ),
    filme("Salto", "23-salto", repetir, &[0, 2, 4, 7, 10, 14]),
    filme("Ramo", "24-ramo", repetir, &[1, 2, 4, 6, 9, 14]),
    filme("Formação", "25-formacao", repetir, &[0, 2, 5, 8, 14, 26]),
    filme(
        "Mergulho",
        "26-mergulho",
        |camera| {
            camera.clicar(60.0, 60.0);
            camera.apertar_de_novo(60.0, 60.0);
        },
        &[0, 2, 4, 7, 12],
    ),
    filme(
        "Bando",
        "27-bando",
        arrastar_escolhidos,
        &[0, 2, 5, 9, 13, 24],
    ),
    filme("Poleiro", "28-poleiro", repetir, &[0, 2, 4, 6, 10]),
    filme(
        "Poleiro",
        "28-poleiro-saida",
        |camera| {
            camera.repetir();
            camera.passar(12);
            camera.repetir();
        },
        &[0, 4, 7, 9, 11],
    ),
    filme("Ninhada", "29-ninhada", repetir, &[1, 3, 5, 8, 15]),
    filme(
        "Respirar",
        "30-respirar",
        |camera| camera.passar(24),
        &[34, 38, 42, 46, 52],
    ),
    filme(
        "Canto",
        "31-canto",
        |camera| camera.passar(12),
        &[0, 3, 6, 9],
    ),
    filme("Trinado", "32-trinado", nada, &[4, 12, 20, 32, 40, 68]),
];
