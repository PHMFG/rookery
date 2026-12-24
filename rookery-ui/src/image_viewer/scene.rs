use std::sync::Arc;

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ContentMask, Entity, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, RenderImage, Styled, Window, canvas, div, px,
    quad, transparent_black,
};
use rookery_tokens::{Color, radius};

use super::Visor;
use super::gestures::ouvir_arrasto;
use crate::appearance::{ComTema, tinta};
use crate::preview::Foto;

pub(super) struct Bloco {
    pub miolo: Bounds<Pixels>,
    pub placa: Bounds<Pixels>,
    pub imagem: Arc<RenderImage>,
}

pub(super) struct Cena {
    pub foto: Foto,
    pub base: Option<Arc<RenderImage>>,
    pub base_em: Vec<Bounds<Pixels>>,
    pub lugar: Bounds<Pixels>,
    pub cabe: bool,
    pub blocos: Vec<Bloco>,
    pub presos: Vec<AnyElement>,
}

fn por_presos(
    visor: &Entity<Visor>,
    area: Bounds<Pixels>,
    janela: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let Some((prender, enquadre)) = visor.read_with(cx, |visor, _| {
        Some((visor.prender.clone()?, visor.enquadre?))
    }) else {
        return Vec::new();
    };
    prender(cx)
        .into_iter()
        .map(|preso| (enquadre.na_tela(preso.ponto), preso.peca))
        .filter(|(ponto, _)| area.contains(ponto))
        .map(|(ponto, peca)| {
            let mut peca = div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(peca)
                .into_any_element();
            let medida = peca.layout_as_root(AvailableSpace::min_size(), janela, cx);
            let canto = Bounds::centered_at(ponto, medida).origin;
            peca.prepaint_at(canto, janela, cx);
            peca
        })
        .collect()
}

fn pintar(cena: Cena, area: Bounds<Pixels>, fundo: Color, janela: &mut Window, cx: &mut App) {
    let mascara = Some(ContentMask { bounds: area });
    janela.with_content_mask(mascara, |janela| {
        let raio_da_foto = if cena.cabe { radius::CONTROL } else { 0.0 };
        match cena.base {
            Some(base) => {
                for parte in cena.base_em {
                    let _sem_espaco_na_gpu = janela.paint_image(
                        parte,
                        cena.lugar,
                        px(raio_da_foto).into(),
                        Arc::clone(&base),
                        0,
                        false,
                    );
                }
            }
            None => cena.foto.pintar(cena.lugar, raio_da_foto, janela),
        }
        for bloco in cena.blocos {
            let _sem_espaco_na_gpu = janela.paint_image(
                bloco.miolo,
                bloco.placa,
                px(0.0).into(),
                bloco.imagem,
                0,
                false,
            );
        }
        arredondar(area, fundo, janela);
        for mut preso in cena.presos {
            preso.paint(janela, cx);
        }
    });
}

fn arredondar(area: Bounds<Pixels>, fundo: Color, janela: &mut Window) {
    let canto = px(radius::CONTROL);
    janela.paint_quad(quad(
        area.dilate(canto),
        canto * 2.0,
        transparent_black(),
        canto,
        tinta(fundo),
        BorderStyle::Solid,
    ));
}

pub(super) fn tela(visor: Entity<Visor>) -> impl IntoElement {
    let a_pintar = visor.clone();
    canvas(
        move |area, janela, cx| {
            let mut cena = visor.update(cx, |visor, cx| visor.arrumar(area, janela, cx))?;
            let mascara = Some(ContentMask { bounds: area });
            cena.presos =
                janela.with_content_mask(mascara, |janela| por_presos(&visor, area, janela, cx));
            Some(cena)
        },
        move |area, cena, janela, cx| {
            if let Some(cena) = cena {
                let fundo = (a_pintar.read(cx).tom)(&cx.tema());
                pintar(cena, area, fundo, janela, cx);
            }
            ouvir_arrasto(&a_pintar, janela);
        },
    )
    .size_full()
}
