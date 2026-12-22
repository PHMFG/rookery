use std::borrow::Cow;

use gpui::{App, FontWeight, Global, Hsla, Pixels, Result, Styled, px, relative};
use rookery_tokens::{Cor, Estilo, FAMILIA, Marca, Modo, Tema};

const FONTES: [&[u8]; 2] = [
    include_bytes!("../fontes/Sora-Regular.ttf"),
    include_bytes!("../fontes/Sora-SemiBold.ttf"),
];

struct Aparencia {
    marca: Marca,
    tema: Tema,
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
    });
    Ok(())
}

pub fn trocar_modo(cx: &mut App, modo: Modo) {
    let marca = cx.global::<Aparencia>().marca;
    cx.set_global(Aparencia {
        marca,
        tema: Tema::novo(&marca, modo),
    });
    cx.refresh_windows();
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
