use std::borrow::Cow;

use gpui::{App, FontWeight, Global, Hsla, Pixels, Result, Styled, px, relative};
use rookery_tokens::{Cor, Estilo, FAMILIA, Marca, Modo, Tema};

use crate::glifo::Glifo;
use crate::{busca, campo_numerico, editor, mosaico, teclado};

const FONTES: [&[u8]; 2] = [
    include_bytes!("../fontes/Sora-Regular.ttf"),
    include_bytes!("../fontes/Sora-SemiBold.ttf"),
];

struct Aparencia {
    marca: Marca,
    tema: Tema,
    glifo: Glifo,
}

impl Global for Aparencia {}

pub trait ComTema {
    fn tema(&self) -> Tema;
}

impl ComTema for App {
    fn tema(&self) -> Tema {
        self.global::<Aparencia>().tema
    }
}

pub fn iniciar(cx: &mut App, marca: Marca, modo: Modo) -> Result<()> {
    cx.text_system()
        .add_fonts(FONTES.map(Cow::Borrowed).to_vec())?;
    cx.set_global(Aparencia {
        marca,
        tema: Tema::novo(&marca, modo),
        glifo: Glifo::TORRE,
    });
    teclado::ligar(cx);
    editor::ligar(cx);
    campo_numerico::ligar(cx);
    busca::ligar(cx);
    mosaico::ligar(cx);
    Ok(())
}

pub fn trocar_modo(cx: &mut App, modo: Modo) {
    let aparencia = cx.global_mut::<Aparencia>();
    aparencia.tema = Tema::novo(&aparencia.marca, modo);
    cx.refresh_windows();
}

pub fn trocar_glifo(cx: &mut App, glifo: Glifo) {
    cx.global_mut::<Aparencia>().glifo = glifo;
    cx.refresh_windows();
}

pub(crate) fn glifo(cx: &App) -> Glifo {
    cx.global::<Aparencia>().glifo
}

pub fn tinta(cor: Cor) -> Hsla {
    gpui::rgba(cor.rgba()).into()
}

pub(crate) fn com_estilo<E: Styled>(elemento: E, estilo: Estilo) -> E {
    elemento
        .font_family(FAMILIA)
        .font_weight(FontWeight(f32::from(estilo.peso)))
        .text_size(tamanho(estilo))
        .line_height(relative(estilo.linha))
}

fn tamanho(estilo: Estilo) -> Pixels {
    px(estilo.tamanho)
}
