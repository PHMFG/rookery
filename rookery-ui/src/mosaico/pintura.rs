use gpui::{
    AnyElement, App, BorderStyle, Bounds, IntoElement, ParentElement, Pixels, SharedString, Styled,
    Window, div, point, px, quad, size, transparent_black,
};
use rookery_tokens::{Cor, altura, raio, texto, traco};

use super::arranjo::{Posto, Vista};
use super::movimentos::pintar_foto;
use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::caixa::{pintar_anel, pintar_caixa, pintar_escolha};
use crate::chegada::pintar_cobertura;
use crate::imagem::Miniatura;
use crate::interruptor::Marcacao;
use crate::medida;
use crate::movimento::contorno::Partida;
use crate::movimento::entrada::surgir;
use crate::movimento::pintura::{Traco, correr_traco, pintar_liso};
use crate::peca::cor_do_anel;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Marca {
    Nenhuma,
    EmFoco,
    Escolhido,
}

pub(super) struct Pintura {
    pub indice: usize,
    pub posto: Posto,
    pub cor: Cor,
    pub imagem: Option<Miniatura>,
    pub marca: Marca,
    pub abertura: f32,
    pub pouso: f32,
    pub dados: Vec<SharedString>,
    pub texto: Option<AnyElement>,
    pub selo: Option<AnyElement>,
}

pub(super) struct Dizeres {
    pub nome: SharedString,
    pub ao_lado: Vec<AnyElement>,
    pub vao: f32,
}

pub(super) fn formato(dizer: String, cx: &App) -> AnyElement {
    com_estilo(div(), texto::ROTULO_PEQUENO)
        .flex_none()
        .text_color(tinta(cx.tema().texto.fraco))
        .child(gpui::Text::new_inaccessible(dizer.into()))
        .into_any_element()
}

pub(super) fn escrever(
    dizeres: Dizeres,
    vista: Vista,
    marca: Marca,
    chegada: f32,
    cx: &App,
) -> AnyElement {
    let tema = cx.tema();
    let cor_do_nome = match marca {
        Marca::Escolhido => tema.texto_acento,
        Marca::Nenhuma | Marca::EmFoco => tema.texto.forte,
    };
    let estilo = match vista {
        Vista::Mosaico | Vista::Grade => texto::ROTULO_PEQUENO,
        Vista::Lista => texto::CORPO_MEDIO,
    };
    let linha = com_estilo(div(), estilo)
        .size_full()
        .flex()
        .items_center()
        .gap(px(dizeres.vao))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .text_color(tinta(cor_do_nome))
                .child(gpui::Text::new_inaccessible(dizeres.nome)),
        )
        .children(dizeres.ao_lado);
    surgir(linha, chegada).into_any_element()
}

pub(super) fn pintar_item(pintura: &Pintura, vista: Vista, janela: &mut Window, cx: &App) {
    let Posto { foto, item, raio } = pintura.posto;
    pintar_foto(foto, raio, pintura.cor, pintura.imagem.as_ref(), janela);
    if pintura.abertura < 1.0 && pintura.imagem.is_some() {
        pintar_cobertura(foto, raio, pintura.cor, pintura.abertura, janela);
    }
    match (vista, pintura.marca) {
        (_, Marca::Nenhuma) => {}
        (Vista::Mosaico | Vista::Grade, Marca::EmFoco) => pintar_anel(foto, raio, 1.0, janela, cx),
        (Vista::Mosaico | Vista::Grade, Marca::Escolhido) => {
            pintar_escolha(foto, pintura.pouso, janela, cx)
        }
        (Vista::Lista, Marca::EmFoco) => contornar_linha(item, 1.0, janela, cx),
        (Vista::Lista, Marca::Escolhido) => {
            contornar_linha(item, pintura.pouso, janela, cx);
            let caixa =
                Bounds::centered_at(foto.center(), size(px(altura::CHIP), px(altura::CHIP)));
            pintar_caixa(caixa, Marcacao::Marcada, pintura.pouso, janela, cx);
        }
    }
}

pub(super) fn riscar_embaixo(linha: Bounds<Pixels>, janela: &mut Window, cx: &App) {
    let espessura = px(traco::FINO);
    let risco = Bounds::new(
        point(linha.left(), linha.bottom() - espessura),
        size(linha.size.width, espessura),
    );
    pintar_liso(risco, 0.0, cx.tema().borda.sutil, janela);
}

fn contornar_linha(linha: Bounds<Pixels>, andado: f32, janela: &mut Window, cx: &App) {
    let traco = Traco {
        raio: raio::CONTROLE,
        espessura: medida::ANEL,
        cor: cor_do_anel(janela, cx),
    };
    correr_traco(linha, &traco, Partida::CantoDeCima, andado, janela);
}

pub(super) fn pintar_laco(moldura: Bounds<Pixels>, janela: &mut Window, cx: &App) {
    janela.paint_quad(quad(
        moldura,
        px(0.0),
        transparent_black(),
        px(medida::ANEL),
        tinta(cx.tema().texto_acento),
        BorderStyle::Solid,
    ));
}
