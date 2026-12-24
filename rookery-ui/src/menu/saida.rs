use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Div, IntoElement, ParentElement, Pixels, ScrollHandle, Styled, canvas,
    div, px,
};
use rookery_tokens::{Cor, espaco, raio};

use super::{Entrada, Menu, lugar_da_linha, tom_do_destaque};
use crate::aparencia::ComTema;
use crate::camada::{Camada, Posicao, suspender};
use crate::desdobra::{Desdobra, Desmanche, Folha};
use crate::divisor::{lugar_do_divisor, lugar_do_titulo};
use crate::medida;
use crate::movimento::compasso::agora;
use crate::movimento::entrada::surgir;
use crate::movimento::pintura::pintar_liso;
use crate::movimento::recorte::Recorte;
use crate::peca::Estado;

#[derive(Clone, Default)]
pub(super) struct LugarNaTela {
    area: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub rolagem: ScrollHandle,
}

impl LugarNaTela {
    pub fn marcar(&self) -> impl IntoElement {
        let marcada = Rc::clone(&self.area);
        canvas(move |area, _, _| marcada.set(Some(area)), |_, (), _, _| {})
            .absolute()
            .inset(px(-rookery_tokens::traco::FINO))
    }
}

pub(super) struct Lista {
    pub entradas: Rc<[Entrada]>,
    pub destaque: Option<usize>,
    pub desdobra: Desdobra,
    pub lugar: LugarNaTela,
}

struct FolhaQueSai {
    desmanche: Desmanche,
    entradas: Rc<[Entrada]>,
    destaque: Option<usize>,
    chegadas: Vec<f32>,
    rolado: Pixels,
}

pub(super) struct Saida {
    folhas: Vec<FolhaQueSai>,
}

impl Lista {
    fn sair(self, desmanche: Desmanche, agora: Instant) -> FolhaQueSai {
        FolhaQueSai {
            desmanche,
            chegadas: (0..self.entradas.len())
                .map(|indice| self.desdobra.chegada_da_linha(indice, agora))
                .collect(),
            entradas: self.entradas,
            destaque: self.destaque,
            rolado: self.lugar.rolagem.offset().y,
        }
    }
}

impl Saida {
    pub fn nova(primeira: Lista, submenu: Option<Lista>, cx: &mut App) -> Option<Self> {
        let agora = agora(cx);
        let desmanche = primeira
            .desdobra
            .desmanchar(primeira.lugar.area.get()?, cx)?;
        let submenu = submenu.and_then(|lista| Some((lista.lugar.area.get()?, lista)));
        let folhas = match submenu {
            None => vec![primeira.sair(desmanche, agora)],
            Some((area, submenu)) => {
                let (desmanche, do_submenu) = desmanche.com_outra(area);
                vec![
                    primeira.sair(desmanche, agora),
                    submenu.sair(do_submenu, agora),
                ]
            }
        };
        Some(Self { folhas })
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        self.folhas
            .iter()
            .all(|folha| folha.desmanche.acabou(agora))
    }

    pub fn desenhar(&self, cx: &App) -> Vec<AnyElement> {
        self.folhas
            .iter()
            .map(|folha| {
                let posicao = Posicao::Ponto(folha.desmanche.area.origin);
                suspender(folha.desenhar(cx), posicao, Camada::Menu).into_any_element()
            })
            .collect()
    }
}

impl FolhaQueSai {
    fn desenhar(&self, cx: &App) -> Div {
        let recorte = self.desmanche.recorte(agora(cx));
        let linhas = self.entradas.iter().zip(&self.chegadas).enumerate().map(
            |(indice, (entrada, chegada))| {
                let destaque = Estado::from(self.destaque == Some(indice));
                linha_que_sai(entrada, destaque, *chegada, &recorte, cx)
            },
        );
        self.desmanche
            .fechar(Folha::flutuante(raio::FLUTUANTE, cx), &recorte, cx)
            .flex()
            .flex_col()
            .p(px(espaco::E4))
            .child(
                div().flex().flex_col().min_h_0().overflow_hidden().child(
                    div()
                        .relative()
                        .top(self.rolado)
                        .flex()
                        .flex_none()
                        .flex_col()
                        .children(linhas),
                ),
            )
    }
}

fn linha_que_sai(
    entrada: &Entrada,
    destaque: Estado,
    chegada: f32,
    recorte: &Recorte,
    cx: &App,
) -> Div {
    let tema = cx.tema();
    match entrada {
        Entrada::Divisor if chegada > 0.0 => {
            lugar_do_divisor().child(cor_lisa(tema.borda.sutil, 0.0, recorte))
        }
        Entrada::Divisor => lugar_do_divisor(),
        Entrada::Grupo(nome) => surgir(
            div().child(lugar_do_titulo(tema.texto.fraco).child(recorte.em(nome.clone()))),
            chegada,
        ),
        Entrada::Item(item) => lugar_da_linha(cx)
            .when(!item.uso.livre(), |linha| linha.opacity(medida::DESATIVADO))
            .children(
                (destaque == Estado::Ativo)
                    .then(|| cor_lisa(tom_do_destaque(cx), raio::CONTROLE, recorte)),
            )
            .child(surgir(Menu::conteudo(item, destaque, recorte, cx), chegada)),
    }
}

fn cor_lisa(cor: Cor, raio: f32, recorte: &Recorte) -> impl IntoElement {
    let recorte = recorte.clone();
    canvas(
        |_, _, _| (),
        move |area, (), janela, _| {
            recorte.pintar(area, janela, |janela| pintar_liso(area, raio, cor, janela));
        },
    )
    .absolute()
    .inset(px(0.0))
}
