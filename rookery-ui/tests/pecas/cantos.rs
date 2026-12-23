use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, Modifiers, ParentElement, Pixels, Point,
    ScrollDelta, ScrollEvent, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutro;
use rookery_ui::{Acervo, BotaoDeIcone, EventoDoMosaico, Icone, Mosaico, Quadro, Selecao, Vista};

use crate::apoio::{Diario, arvore, clicar_em, montar, quadros_pedidos, teclar};

const DEPOIS_DE_ROLAR: Duration = Duration::from_secs(1);

struct ComSelo(usize);

impl Acervo for ComSelo {
    fn total(&self) -> usize {
        self.0
    }

    fn quadro(&self, _indice: usize) -> Quadro {
        Quadro {
            largura: 1.0,
            altura: 1.0,
            cor: neutro::N300,
        }
    }

    fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }

    fn selo(&self, indice: usize) -> Option<String> {
        (indice == 1).then(|| "0:12".to_owned())
    }
}

struct Prova<'a> {
    mosaico: Entity<Mosaico>,
    fatos: Diario,
    cx: &'a mut VisualTestContext,
}

impl Prova<'_> {
    fn mudar(&mut self, mudanca: impl FnOnce(&mut Mosaico, &mut Context<Mosaico>)) {
        self.cx.update(|_, cx| self.mosaico.update(cx, mudanca));
        self.cx.run_until_parked();
    }

    fn foto(&mut self, indice: usize) -> Bounds<Pixels> {
        let foto = self.cx.update(|_, cx| self.mosaico.read(cx).foto(indice));
        foto.expect("o item está na tela").origem()
    }

    fn passar_em(&mut self, indice: usize) {
        let meio = self.foto(indice).center();
        self.passar_no_ponto(meio);
    }

    fn passar_no_ponto(&mut self, ponto: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(ponto, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn com_acoes(&mut self) -> Option<String> {
        arvore(self.cx)
            .nos()
            .iter()
            .find_map(|no| no.nome().strip_prefix("Ações de ").map(str::to_owned))
    }

    fn escolhidos(&mut self) -> Vec<usize> {
        self.cx
            .update(|_, cx| self.mosaico.read(cx).selecao().indices().collect())
    }
}

fn provar(cx: &mut TestAppContext, total: usize) -> Prova<'_> {
    let fatos = Diario::default();
    let (cliques, eventos) = (fatos.clone(), fatos.clone());
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let mosaico = cx.new(|cx| {
            Mosaico::novo(Arc::new(ComSelo(total)), cx).com_acoes(move |indice, _| {
                let cliques = cliques.clone();
                vec![
                    BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito")
                        .ao_clicar(move |_, _, _| cliques.anotar(format!("favorito {indice}"))),
                    BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações"),
                ]
            })
        });
        cx.subscribe(&mosaico, move |_, evento, _| {
            if let EventoDoMosaico::Abriu(indice) = evento {
                eventos.anotar(format!("abriu {indice}"));
            }
        })
        .detach();
        mosaico.focus_handle(cx).focus(janela, cx);
        guardado = Some(mosaico.clone());
        Box::new(move |_, _| div().w(px(600.0)).h(px(400.0)).child(mosaico.clone()))
    });
    Prova {
        mosaico: guardado.expect("o mosaico foi montado"),
        fatos,
        cx,
    }
}

fn na_estrela(foto: Bounds<Pixels>) -> Point<Pixels> {
    point(
        foto.right() - px(4.0 + 2.0 + 28.0 + 2.0 + 14.0),
        foto.top() + px(4.0 + 2.0 + 14.0),
    )
}

#[gpui::test]
fn as_acoes_acompanham_o_mouse_e_somem_quando_ele_sai(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    assert_eq!(prova.com_acoes(), None);
    prova.passar_em(2);
    assert_eq!(prova.com_acoes().as_deref(), Some("Item 3"));
    prova.passar_em(4);
    assert_eq!(prova.com_acoes().as_deref(), Some("Item 5"));
    let no_vao = prova.foto(0).origin - point(px(6.0), px(6.0));
    prova.passar_no_ponto(no_vao);
    assert_eq!(prova.com_acoes(), None);
    prova.passar_em(4);
    prova.passar_no_ponto(point(px(2.0), px(2.0)));
    assert_eq!(prova.com_acoes(), None);
}

#[gpui::test]
fn clicar_na_acao_nao_escolhe_nem_abre_e_o_teclado_continua_no_mosaico(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    prova.mudar(|mosaico, cx| mosaico.trocar_selecao(Selecao::so(3), cx));
    prova.passar_em(2);
    let estrela = na_estrela(prova.foto(2));
    prova.passar_no_ponto(estrela);
    assert_eq!(prova.com_acoes().as_deref(), Some("Item 3"));
    clicar_em(prova.cx, estrela, 2);
    assert_eq!(prova.fatos.fatos(), ["favorito 2", "favorito 2"]);
    assert_eq!(prova.escolhidos(), [3]);
    teclar(prova.cx, "right");
    assert_eq!(prova.escolhidos(), [4]);
}

#[gpui::test]
fn tab_chega_as_acoes_do_item_em_foco(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    teclar(prova.cx, "right right");
    assert_eq!(prova.com_acoes().as_deref(), Some("Item 2"));
    teclar(prova.cx, "tab");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Favorito");
    teclar(prova.cx, "enter");
    assert_eq!(prova.fatos.fatos(), ["favorito 1"]);
    teclar(prova.cx, "tab");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Mais ações");
    teclar(prova.cx, "shift-tab shift-tab right");
    assert_eq!(prova.escolhidos(), [2]);
}

#[gpui::test]
fn quando_o_item_com_a_acao_em_foco_sai_o_foco_volta_ao_mosaico(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    teclar(prova.cx, "right tab");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Favorito");
    prova.mudar(|mosaico, cx| {
        mosaico.excluir(&Selecao::so(0), Arc::new(ComSelo(299)), cx);
    });
    teclar(prova.cx, "right");
    assert_eq!(prova.escolhidos().len(), 1);
}

#[gpui::test]
fn rolar_esconde_as_acoes_ate_a_tela_parar(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    prova.passar_em(1);
    let position = prova.foto(1).center();
    prova.cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-196.0))),
        ..ScrollEvent::default()
    });
    assert_eq!(prova.com_acoes(), None);
    prova.cx.executor().advance_clock(DEPOIS_DE_ROLAR);
    prova.cx.run_until_parked();
    assert_eq!(prova.com_acoes().as_deref(), Some("Item 5"));
}

#[gpui::test]
fn na_lista_nao_ha_acoes_por_cima_da_linha(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    prova.mudar(|mosaico, cx| mosaico.trocar_vista(Vista::Lista, cx));
    prova.passar_em(2);
    assert_eq!(prova.com_acoes(), None);
}

#[gpui::test]
fn o_leitor_de_tela_diz_o_selo_e_a_tela_parada_nao_pede_quadros(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 3);
    prova.passar_em(1);
    let arvore = arvore(prova.cx);
    assert_eq!(arvore.no("ListBoxOption", "Item 2").descricao(), "0:12");
    assert_eq!(arvore.no("ListBoxOption", "Item 1").descricao(), "");
    assert_eq!(quadros_pedidos(prova.cx), 0);
}
