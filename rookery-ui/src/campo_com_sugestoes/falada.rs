use gpui::accesskit::Live;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, Role,
    Stateful, StatefulInteractiveElement, Styled, div, px,
};
use rookery_tokens::altura;

use super::{CampoComSugestoes, Lista, MARGEM, quantas, topo_da};
use crate::camada::{Posicao, pousar};

impl<C: Clone + PartialEq + 'static> CampoComSugestoes<C> {
    pub(super) fn falada(
        &self,
        lista: &Lista<C>,
        visivel: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<C> {
        let a_vista = lista.a_vista(visivel);
        let destacada = self.destacada();
        let longe = destacada.filter(|indice| !a_vista.contains(indice));
        let opcoes: Vec<_> = a_vista
            .chain(longe)
            .map(|indice| opcao_falada(lista, indice, destacada == Some(indice), cx))
            .collect();
        let caixa = div()
            .id("lista")
            .role(Role::ListBox)
            .aria_label(self.nome.clone())
            .relative()
            .w_full()
            .h(visivel + px(2.0 * MARGEM))
            .children(opcoes);
        let contagem = div()
            .id("quantas")
            .role(Role::Status)
            .aria_value(quantas(lista.opcoes.len()))
            .a11y_synthetic_children(|arvore| arvore.parent_node().set_live(Live::Polite));
        pousar(
            div().child(caixa).child(contagem),
            Posicao::AbaixoComAMesmaLargura,
        )
    }
}

fn opcao_falada<C: Clone + PartialEq + 'static>(
    lista: &Lista<C>,
    indice: usize,
    destacada: bool,
    cx: &mut Context<CampoComSugestoes<C>>,
) -> Stateful<Div> {
    let opcao = &lista.opcoes[indice];
    let lugar = format!("{} de {}", indice + 1, lista.opcoes.len());
    let descricao = match opcao.numero {
        Some(numero) => format!("{numero}, opção {lugar}"),
        None => format!("opção {lugar}"),
    };
    let chave = opcao.chave.clone();
    let peca = cx.weak_entity();
    div()
        .id(("opcao", indice))
        .role(Role::ListBoxOption)
        .aria_label(opcao.nome.clone())
        .aria_description(descricao)
        .aria_position_in_set(indice + 1)
        .aria_size_of_set(lista.opcoes.len())
        .aria_selected(destacada)
        .when(destacada, |opcao| opcao.aria_active_descendant())
        .on_a11y_action(AccessibleAction::Click, move |_, _, cx| {
            let _peca_saiu = peca.update(cx, |peca, cx| peca.escolher(&chave, cx));
        })
        .absolute()
        .top(px(MARGEM) + topo_da(indice) + lista.alca.offset().y)
        .left(px(MARGEM))
        .right(px(MARGEM))
        .h(px(altura::CONTROLE))
}
