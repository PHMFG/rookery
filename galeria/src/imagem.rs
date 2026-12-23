use gpui::{
    App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Role, StatefulInteractiveElement, Styled, Window, div, px,
};
use image::{Rgb, RgbImage};
use rookery_tokens::{Cor, altura, espaco, raio, texto};
use rookery_ui::{
    Botao, ComTema, Dica, EventoDoVisor, Foto, PontoDaImagem, Preso, Texto, Visor, tinta,
};

const CEU: Cor = Cor::hex(0xE8C9A8);
const MORRO: Cor = Cor::hex(0x8A5A3A);
const SOL: Cor = Cor::hex(0x6A4A7A);
const MEDIDA: (u32, u32) = (3000, 2000);
const LARGURA_DO_ZOOM: f32 = 96.0;
const PRIMEIRAS: [PontoDaImagem; 2] = [
    PontoDaImagem { x: 0.6, y: 0.478 },
    PontoDaImagem { x: 0.33, y: 0.389 },
];

pub(crate) struct Imagem {
    pub visor: Entity<Visor>,
    anotando: bool,
}

impl Imagem {
    pub fn nova(cx: &mut Context<Self>) -> Self {
        let marcas = cx.new(|_| PRIMEIRAS.to_vec());
        let presas = marcas.clone();
        let visor = cx.new(|cx| {
            let mut visor = Visor::novo(cx).prender(move |cx| {
                let pontos = presas.read(cx).clone();
                pontos
                    .into_iter()
                    .enumerate()
                    .map(|(indice, ponto)| Preso::novo(ponto, marca(indice + 1, cx)))
                    .collect()
            });
            let proporcao = MEDIDA.1 as f32 / MEDIDA.0 as f32;
            let foto = Foto::nova("tuiuiu-no-ninho.png", MORRO, Bounds::default(), proporcao);
            let (largura, altura) = MEDIDA;
            visor.mostrar(foto, move || Some(paisagem(largura, altura).into()), cx);
            visor
        });
        cx.observe(&visor, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&visor, move |imagem, visor, evento, cx| {
            if let EventoDoVisor::Clicou(ponto) = evento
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

fn cor_em(x: f32, y: f32) -> Cor {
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
    let tema = cx.tema();
    let nome = format!("Anotação {numero}");
    div()
        .id(("anotacao", numero))
        .role(Role::Button)
        .aria_label(nome.clone())
        .tooltip(Dica::nova(nome).ao_passar())
        .flex()
        .items_center()
        .justify_center()
        .size(px(altura::CHIP))
        .rounded(px(raio::CELULA))
        .bg(tinta(tema.acento))
        .child(
            Texto::novo(numero.to_string(), texto::ROTULO_PEQUENO)
                .cor(tema.sobre_acento)
                .mudo(),
        )
}

impl Render for Imagem {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let recado = if self.anotando {
            "Clique no lugar da anotação."
        } else {
            "Pinça, clique duplo, ⌘0 e ⌘9 mudam o zoom."
        };
        let anotar = Botao::novo("anotar", "Anotar").ao_clicar(cx.listener(|imagem, _, _, cx| {
            imagem.anotando = true;
            cx.notify();
        }));
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(espaco::E8))
            .p(px(espaco::E12))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(espaco::E12))
                    .child(Texto::novo(recado, texto::ROTULO_PEQUENO).cor(cx.tema().texto.fraco))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(espaco::E12))
                            .child(anotar)
                            .child(
                                div()
                                    .w(px(LARGURA_DO_ZOOM))
                                    .child(Visor::deslizante(&self.visor, cx)),
                            ),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.visor.clone()))
    }
}
