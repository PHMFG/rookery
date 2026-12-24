use gpui::{
    App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Role, StatefulInteractiveElement, Styled, Window, div, px,
};
use image::{Rgb, RgbImage};
use rookery_tokens::{Color, height, radius, space, text};
use rookery_ui::{
    Attached, Button, ImagePoint, ImageViewer, Label, Photo, ThemeExt, Tooltip, ViewerEvent,
    to_hsla,
};

const CEU: Color = Color::hex(0xE8C9A8);
const MORRO: Color = Color::hex(0x8A5A3A);
const SOL: Color = Color::hex(0x6A4A7A);
const MEDIDA: (u32, u32) = (3000, 2000);
const LARGURA_DO_ZOOM: f32 = 96.0;
const PRIMEIRAS: [ImagePoint; 2] = [
    ImagePoint { x: 0.6, y: 0.478 },
    ImagePoint { x: 0.33, y: 0.389 },
];

pub(crate) struct Imagem {
    pub visor: Entity<ImageViewer>,
    anotando: bool,
}

impl Imagem {
    pub fn nova(cx: &mut Context<Self>) -> Self {
        let marcas = cx.new(|_| PRIMEIRAS.to_vec());
        let presas = marcas.clone();
        let visor = cx.new(|cx| {
            let mut visor = ImageViewer::new(cx).attach(move |cx| {
                let pontos = presas.read(cx).clone();
                pontos
                    .into_iter()
                    .enumerate()
                    .map(|(indice, ponto)| Attached::new(ponto, marca(indice + 1, cx)))
                    .collect()
            });
            let proporcao = MEDIDA.1 as f32 / MEDIDA.0 as f32;
            let foto = Photo::new("tuiuiu-no-ninho.png", MORRO, Bounds::default(), proporcao);
            let (largura, altura) = MEDIDA;
            visor.show(foto, move || Some(paisagem(largura, altura).into()), cx);
            visor
        });
        cx.observe(&visor, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&visor, move |imagem, visor, evento, cx| {
            if let ViewerEvent::Clicked(ponto) = evento
                && std::mem::take(&mut imagem.anotando)
            {
                marcas.update(cx, |marcas, _| marcas.push(*ponto));
                visor.update(cx, |_, cx| cx.notify());
                cx.notify();
            }
        })
        .detach();
        Self {
            visor,
            anotando: false,
        }
    }
}

fn paisagem(largura: u32, altura: u32) -> RgbImage {
    RgbImage::from_fn(largura, altura, |x, y| {
        let cor = cor_em(x as f32 / largura as f32, y as f32 / altura as f32);
        let [vermelho, verde, azul, _] = cor.rgba().to_be_bytes();
        Rgb([vermelho, verde, azul])
    })
}

fn cor_em(x: f32, y: f32) -> Color {
    let encosta = 0.75 - 0.45 * (1.0 - (x - 0.42).abs() * 2.2).max(0.0);
    if y > encosta {
        MORRO
    } else if (x - 0.68).hypot(y - 0.24) < 0.1 {
        SOL
    } else {
        CEU
    }
}

fn marca(numero: usize, cx: &App) -> impl IntoElement {
    let tema = cx.theme();
    let nome = format!("Anotação {numero}");
    div()
        .id(("anotacao", numero))
        .role(Role::Button)
        .aria_label(nome.clone())
        .tooltip(Tooltip::new(nome).on_hover())
        .flex()
        .items_center()
        .justify_center()
        .size(px(height::CHIP))
        .rounded(px(radius::CELL))
        .bg(to_hsla(tema.accent))
        .child(
            Label::new(numero.to_string(), text::LABEL_SMALL)
                .color(tema.on_accent)
                .silent(),
        )
}

impl Render for Imagem {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let recado = if self.anotando {
            "Clique no lugar da anotação."
        } else {
            "Pinça, clique duplo, ⌘0 e ⌘9 mudam o zoom."
        };
        let anotar = Button::new("anotar", "Anotar").on_click(cx.listener(|imagem, _, _, cx| {
            imagem.anotando = true;
            cx.notify();
        }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .p(px(space::S12))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(space::S12))
                    .child(Label::new(recado, text::LABEL_SMALL).color(cx.theme().text.weak))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(space::S12))
                            .child(anotar)
                            .child(
                                div()
                                    .w(px(LARGURA_DO_ZOOM))
                                    .child(ImageViewer::zoom_slider(&self.visor, cx)),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.visor.clone()))
    }
}
