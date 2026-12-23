use std::cell::RefCell;
use std::rc::Rc;

use gpui::accesskit::{self, NodeId};
use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, Pixels, Role,
    StatefulInteractiveElement, Styled, Window, div,
};

use super::Mosaico;
use super::pintura::{Marca, Pintura};

pub(super) struct Falado {
    pub indice: usize,
    pub no: accesskit::Node,
    pub chave: Option<NodeId>,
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
                no: no_do_item(pintura, self.acervo.nome(pintura.indice), total, janela),
                chave: None,
            })
            .collect();
        let atual = pinturas
            .iter()
            .find(|pintura| em_foco == Some(pintura.indice))
            .map(|pintura| item_em_foco(pintura, self.acervo.nome(pintura.indice), total));
        (falados, atual)
    }
}

fn no_do_item(pintura: &Pintura, nome: String, total: usize, janela: &Window) -> accesskit::Node {
    let escala = janela.scale_factor();
    let em_pixels = |ponto: Pixels| f64::from(f32::from(ponto) * escala);
    let mut no = accesskit::Node::new(Role::ListBoxOption);
    no.set_label(nome);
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

fn item_em_foco(pintura: &Pintura, nome: String, total: usize) -> AnyElement {
    div()
        .id(("item", pintura.indice))
        .role(Role::ListBoxOption)
        .aria_label(nome)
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
                mosaico.foco.focus(janela, cx);
                mosaico.pousar_em(indice, cx, |escolha| escolha.so(indice));
            });
        });
    }
}
