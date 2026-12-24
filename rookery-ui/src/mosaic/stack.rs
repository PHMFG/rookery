use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, IntoElement, ParentElement, Pixels, Point, Render, SharedString, Styled,
    Window, canvas, div, point, px, size,
};
use rookery_tokens::{Color, curve, duration, radius, space};

use super::arrangement::a_caminho;
use super::motions::pintar_foto;
use crate::brood::ENTRE_CARTOES;
use crate::image::Miniatura;
use crate::motion::clock::{agora, no_proximo_quadro};
use crate::motion::entrance::surgir;
use crate::motion::playback::Deslize;
use crate::tooltip::balao;
use crate::unfold::Desdobra;

pub(super) const CARTOES_NA_PILHA: usize = 3;
const LADO: f32 = 96.0;
const DEGRAU: f32 = space::S8;
const CHEGADA: Duration = Duration::from_millis(400 + 2 * 33 + 67);

pub(super) struct CartaoArrastado {
    pub foto: Bounds<Pixels>,
    pub cor: Color,
    pub imagem: Option<Miniatura>,
}

pub(super) struct Pilha {
    pub cartoes: Vec<CartaoArrastado>,
    pub quantos: SharedString,
    pub desde: Option<Instant>,
}

fn no_cursor(foto: Bounds<Pixels>, mouse: Point<Pixels>, degrau: usize) -> Bounds<Pixels> {
    let maior = f32::from(foto.size.width.max(foto.size.height)).max(1.0);
    let escala = (LADO / maior).min(1.0);
    let desvio = px(DEGRAU * (degrau + 1) as f32);
    Bounds::new(
        mouse + point(desvio, desvio),
        size(foto.size.width * escala, foto.size.height * escala),
    )
}

impl Pilha {
    fn lugares(&self, mouse: Point<Pixels>, agora: Instant) -> Vec<Bounds<Pixels>> {
        self.cartoes
            .iter()
            .enumerate()
            .map(|(degrau, cartao)| {
                let para = no_cursor(cartao.foto, mouse, degrau);
                self.desde.map_or(para, |desde| {
                    let deslize =
                        Deslize::novo(duration::SLIDE, desde + ENTRE_CARTOES * degrau as u32);
                    a_caminho(cartao.foto, para, deslize.andado(curve::SPRING, agora))
                })
            })
            .collect()
    }

    fn contagem(&self, agora: Instant) -> f32 {
        self.desde.map_or(1.0, |desde| {
            Deslize::novo(duration::TEXT, desde + CHEGADA).andado(curve::EASE_OUT, agora)
        })
    }
}

impl Render for Pilha {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let agora = agora(cx);
        let contagem = self.contagem(agora);
        if contagem < 1.0 {
            no_proximo_quadro(janela);
        }
        let mouse = janela.mouse_position();
        let fotos: Vec<_> = self
            .lugares(mouse, agora)
            .into_iter()
            .zip(&self.cartoes)
            .map(|(lugar, cartao)| (lugar, cartao.cor, cartao.imagem.clone()))
            .collect();
        let pilha = canvas(
            |_, _, _| (),
            move |_, (), janela, _| {
                for (lugar, cor, imagem) in fotos.into_iter().rev() {
                    pintar_foto(lugar, radius::CONTROL, cor, imagem.as_ref(), janela);
                }
            },
        );
        let etiqueta = balao(self.quantos.clone(), None, Desdobra::pronta(), cx);
        let varios = self.cartoes.len() > 1;
        let folga = px(DEGRAU);
        div()
            .child(pilha.absolute().size_full())
            .children((varios && contagem > 0.0).then(|| {
                let origem = mouse + point(folga * 2.0, folga * 2.0);
                gpui::anchored()
                    .position(origem)
                    .child(surgir(etiqueta, contagem))
            }))
    }
}

#[cfg(test)]
mod testes {
    use rookery_tokens::neutral;

    use super::*;

    fn pilha(quantos: usize, desde: Option<Instant>) -> Pilha {
        let foto = Bounds::new(point(px(300.0), px(200.0)), size(px(192.0), px(96.0)));
        Pilha {
            cartoes: (0..quantos)
                .map(|_| CartaoArrastado {
                    foto,
                    cor: neutral::N300,
                    imagem: None,
                })
                .collect(),
            quantos: "3 itens".into(),
            desde,
        }
    }

    #[test]
    fn os_cartoes_correm_ate_o_cursor_e_param_com_oito_de_diferenca() {
        let inicio = Instant::now();
        let pilha = pilha(3, Some(inicio));
        let mouse = point(px(50.0), px(60.0));
        assert_eq!(pilha.lugares(mouse, inicio)[0], pilha.cartoes[0].foto);
        let fim = pilha.lugares(mouse, inicio + Duration::from_millis(466));
        assert_eq!(fim[0].origin, point(px(58.0), px(68.0)));
        assert_eq!(fim[2].origin, point(px(74.0), px(84.0)));
        assert_eq!(fim[0].size, size(px(96.0), px(48.0)));
        assert_eq!(pilha.contagem(inicio + Duration::from_millis(500)), 0.0);
        assert_eq!(pilha.contagem(inicio + Duration::from_millis(800)), 1.0);
    }

    #[test]
    fn um_item_so_acompanha_a_mao() {
        let agora = Instant::now();
        let mouse = point(px(50.0), px(60.0));
        assert_eq!(
            pilha(1, None).lugares(mouse, agora)[0].origin,
            point(px(58.0), px(68.0))
        );
    }
}
