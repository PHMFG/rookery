use std::cell::RefCell;
use std::rc::Rc;

use gpui::accesskit::{self, NodeId};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, Pixels, Role,
    StatefulInteractiveElement, Styled, Window, div,
};

use super::Mosaico;
use super::arrangement::Vista;
use super::painting::{Marca, Pintura};

pub(super) struct Falado {
    pub indice: usize,
    pub no: accesskit::Node,
    pub chave: Option<NodeId>,
}

struct Dito {
    nome: String,
    detalhe: Option<String>,
}

pub(super) type Falados = Rc<RefCell<Vec<Falado>>>;

impl Mosaico {
    fn falar(&self, pinturas: &[Pintura], janela: &Window) -> (Vec<Falado>, Option<AnyElement>) {
        let em_foco = self.em_foco().filter(|_| self.foco.is_focused(janela));
        let total = self.acervo.total();
        let falados = pinturas
            .iter()
            .filter(|pintura| em_foco != Some(pintura.indice))
            .map(|pintura| Falado {
                indice: pintura.indice,
                no: no_do_item(pintura, self.dito(pintura), total, janela),
                chave: None,
            })
            .collect();
        let atual = pinturas
            .iter()
            .find(|pintura| em_foco == Some(pintura.indice))
            .map(|pintura| item_em_foco(pintura, self.dito(pintura), total));
        (falados, atual)
    }

    fn dito(&self, pintura: &Pintura) -> Dito {
        Dito {
            nome: self.acervo.nome(pintura.indice),
            detalhe: match self.vista {
                Vista::Mosaico | Vista::Grade => self.acervo.selo(pintura.indice),
                Vista::Lista => self.dados_ditos(&pintura.dados),
            },
        }
    }

    fn escolher_pelo_leitor(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        self.foco.focus(janela, cx);
        if self.ja_desenhou_este_acervo() {
            self.pousar_em(indice, cx, |escolha| escolha.so(indice));
        }
    }

    fn ja_desenhou_este_acervo(&self) -> bool {
        self.primeiro_visivel.is_some()
    }
}

fn no_do_item(pintura: &Pintura, dito: Dito, total: usize, janela: &Window) -> accesskit::Node {
    let escala = janela.scale_factor();
    let em_pixels = |ponto: Pixels| f64::from(f32::from(ponto) * escala);
    let mut no = accesskit::Node::new(Role::ListBoxOption);
    no.set_label(dito.nome);
    if let Some(detalhe) = dito.detalhe {
        no.set_description(detalhe);
    }
    no.set_selected(pintura.marca == Marca::Escolhido);
    no.set_position_in_set(pintura.indice + 1);
    no.set_size_of_set(total);
    no.set_bounds(accesskit::Rect {
        x0: em_pixels(pintura.posto.item.left()),
        y0: em_pixels(pintura.posto.item.top()),
        x1: em_pixels(pintura.posto.item.right()),
        y1: em_pixels(pintura.posto.item.bottom()),
    });
    no.add_action(accesskit::Action::Click);
    no
}

fn item_em_foco(pintura: &Pintura, dito: Dito, total: usize) -> AnyElement {
    div()
        .id(("item", pintura.indice))
        .role(Role::ListBoxOption)
        .aria_label(dito.nome)
        .when_some(dito.detalhe, |item, detalhe| item.aria_description(detalhe))
        .aria_selected(pintura.marca == Marca::Escolhido)
        .aria_position_in_set(pintura.indice + 1)
        .aria_size_of_set(total)
        .aria_active_descendant()
        .w(pintura.posto.item.size.width)
        .h(pintura.posto.item.size.height)
        .into_any_element()
}

pub(super) fn falar(
    mosaico: &Entity<Mosaico>,
    pinturas: &[Pintura],
    falados: &Falados,
    janela: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !janela.is_a11y_active() {
        return None;
    }
    let (itens, atual) = mosaico.read(cx).falar(pinturas, janela);
    *falados.borrow_mut() = itens;
    let mut atual = atual?;
    let lugar = pinturas
        .iter()
        .find(|pintura| mosaico.read(cx).em_foco() == Some(pintura.indice))?
        .posto
        .item;
    atual.prepaint_as_root(lugar.origin, lugar.size.map(Into::into), janela, cx);
    Some(atual)
}

pub(super) fn ouvir_cliques(mosaico: &Entity<Mosaico>, falados: &[Falado], janela: &mut Window) {
    for falado in falados {
        let Some(chave) = falado.chave else {
            continue;
        };
        let (mosaico, indice) = (mosaico.clone(), falado.indice);
        janela.on_a11y_action(chave, accesskit::Action::Click, move |_, janela, cx| {
            mosaico.update(cx, |mosaico, cx| {
                mosaico.escolher_pelo_leitor(indice, janela, cx);
            });
        });
    }
}

#[cfg(test)]
mod testes {
    use std::sync::Arc;

    use gpui::TestAppContext;
    use rookery_tokens::{Brand, ColorMode, neutral};

    use super::*;
    use crate::mosaic::{Acervo, Quadro};
    use crate::selection::Selecao;

    struct Quadrados(usize);

    impl Acervo for Quadrados {
        fn total(&self) -> usize {
            self.0
        }

        fn quadro(&self, _indice: usize) -> Quadro {
            Quadro {
                largura: 1.0,
                altura: 1.0,
                cor: neutral::N300,
            }
        }

        fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
            None
        }
    }

    #[gpui::test]
    fn clique_do_leitor_antes_do_desenho_nao_escolhe_outro_item(cx: &mut TestAppContext) {
        cx.update(|cx| crate::iniciar(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("as fontes vêm no pacote");
        let (mosaico, cx) = cx.add_window_view(|_, cx| Mosaico::novo(Arc::new(Quadrados(5)), cx));
        cx.update(|janela, cx| {
            mosaico.update(cx, |mosaico, cx| {
                mosaico.escolher_pelo_leitor(4, janela, cx);
                assert_eq!(*mosaico.selecao(), Selecao::so(4));
                mosaico.excluir(&Selecao::so(0), Arc::new(Quadrados(4)), cx);
                mosaico.escolher_pelo_leitor(4, janela, cx);
                assert!(mosaico.selecao().vazia(), "a lista nova só vai até o 3");
            });
        });
        cx.update(|janela, cx| {
            mosaico.update(cx, |mosaico, cx| {
                mosaico.escolher_pelo_leitor(3, janela, cx);
                assert_eq!(*mosaico.selecao(), Selecao::so(3));
            });
        });
    }
}
