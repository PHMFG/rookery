use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, InputEvent, Modifiers, MouseButton,
    MouseUpEvent, ParentElement, Pixels, Point, ScrollDelta, ScrollEvent, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{
    Acervo, BotaoDeIcone, Dialogo, EventoDoMosaico, Icone, ItemDeMenu, Menu, Mosaico, Quadro,
    Selecao, Vista,
};

use crate::support::{Diario, arvore, clicar_em, montar, quadros_pedidos, so_o_clique, teclar};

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
            cor: neutral::N300,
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
    avisos: Rc<Cell<usize>>,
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
    let (fatos, avisos) = (Diario::default(), Rc::<Cell<usize>>::default());
    let (cliques, eventos, contados) = (fatos.clone(), fatos.clone(), Rc::clone(&avisos));
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let dialogo = cx.new(|cx| Dialogo::novo("Apagar?", "Não volta.", "Apagar", cx));
        let perguntar = dialogo.clone();
        let apagar = ItemDeMenu::novo("Tirar da pasta").ao_escolher(move |janela, cx| {
            perguntar.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
        });
        let menu = cx.new(|cx| Menu::novo("Ações do item", [apagar.into()], cx));
        let opcoes = menu.clone();
        let mosaico = cx.new(|cx| {
            Mosaico::novo(Arc::new(ComSelo(total)), cx).com_acoes(move |indice, _| {
                let cliques = cliques.clone();
                vec![
                    BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito")
                        .ao_clicar(move |_, _, _| cliques.anotar(format!("favorito {indice}"))),
                    BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações")
                        .ao_clicar(Menu::alternador(&opcoes)),
                ]
            })
        });
        cx.subscribe(&mosaico, move |_, evento, _| {
            if let EventoDoMosaico::Abriu(indice) = evento {
                eventos.anotar(format!("abriu {indice}"));
            }
        })
        .detach();
        cx.observe(&mosaico, move |_, _| contados.set(contados.get() + 1))
            .detach();
        mosaico.focus_handle(cx).focus(janela, cx);
        guardado = Some(mosaico.clone());
        Box::new(move |_, _| {
            div()
                .w(px(600.0))
                .child(div().h(px(400.0)).child(mosaico.clone()))
                .child(menu.clone())
                .child(dialogo.clone())
        })
    });
    Prova {
        mosaico: guardado.expect("o mosaico foi montado"),
        fatos,
        avisos,
        cx,
    }
}

fn na_estrela(foto: Bounds<Pixels>) -> Point<Pixels> {
    point(
        foto.right() - px(4.0 + 2.0 + 28.0 + 2.0 + 14.0),
        foto.top() + px(4.0 + 2.0 + 14.0),
    )
}

const TROCAS: [fn(&mut Prova<'_>); 2] = [
    |prova| {
        prova.cx.update(|janela, cx| {
            prova.mosaico.update(cx, |mosaico, cx| {
                mosaico.trocar_acervo(Arc::new(ComSelo(301)), janela, cx);
            });
        });
    },
    |prova| {
        prova.mudar(|mosaico, cx| {
            mosaico.excluir(&Selecao::so(0), Arc::new(ComSelo(299)), cx);
        });
    },
];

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

#[gpui::test]
fn trocar_a_lista_com_a_acao_apertada_nao_age_em_outro_item(cx: &mut TestAppContext) {
    for trocar in TROCAS {
        let mut prova = provar(cx, 300);
        prova.passar_em(2);
        let estrela = na_estrela(prova.foto(2));
        prova.passar_no_ponto(estrela);
        let sem_teclas = Modifiers::default();
        prova
            .cx
            .simulate_mouse_down(estrela, MouseButton::Left, sem_teclas);
        trocar(&mut prova);
        prova.cx.run_until_parked();
        prova
            .cx
            .simulate_mouse_up(estrela, MouseButton::Left, sem_teclas);
        assert_eq!(prova.fatos.fatos(), Vec::<String>::new());
        clicar_em(prova.cx, estrela, 1);
        assert_eq!(prova.fatos.fatos(), ["favorito 2"]);
    }
}

#[gpui::test]
fn soltar_antes_de_a_lista_nova_aparecer_nao_age_no_item_da_antiga(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    prova.passar_em(2);
    let position = na_estrela(prova.foto(2));
    prova.passar_no_ponto(position);
    prova
        .cx
        .simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
    prova.cx.update(|janela, cx| {
        prova.mosaico.update(cx, |mosaico, cx| {
            mosaico.trocar_acervo(Arc::new(ComSelo(301)), janela, cx);
        });
        let soltou = MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseUpEvent::default()
        };
        janela.dispatch_event(soltou.to_platform_input(), cx);
    });
    assert_eq!(prova.fatos.fatos(), Vec::<String>::new());
}

#[gpui::test]
fn fechar_o_menu_da_acao_devolve_o_teclado_ao_botao(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    teclar(prova.cx, "right right tab tab enter");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Tirar da pasta");
    assert_eq!(prova.com_acoes().as_deref(), Some("Item 2"));
    teclar(prova.cx, "escape");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Mais ações");
    teclar(prova.cx, "enter enter");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Apagar");
    teclar(prova.cx, "escape");
    assert_eq!(arvore(prova.cx).nome_em_foco(), "Mais ações");
    teclar(prova.cx, "shift-tab shift-tab right");
    assert_eq!(prova.escolhidos(), [2]);
}

#[gpui::test]
fn se_o_item_sai_com_o_menu_aberto_o_teclado_volta_ao_mosaico(cx: &mut TestAppContext) {
    let mut prova = provar(cx, 300);
    teclar(prova.cx, "right right tab tab enter");
    prova.mudar(|mosaico, cx| {
        mosaico.excluir(&Selecao::so(1), Arc::new(ComSelo(299)), cx);
    });
    teclar(prova.cx, "escape right");
    assert_eq!(prova.escolhidos().len(), 1);
}

#[gpui::test]
fn o_mouse_so_pede_desenho_quando_as_acoes_mudam_de_item(cx: &mut TestAppContext) {
    for vista in [Vista::Mosaico, Vista::Lista] {
        let mut prova = provar(cx, 300);
        prova.mudar(|mosaico, cx| mosaico.trocar_vista(vista, cx));
        prova.passar_em(2);
        let (antes, meio) = (prova.avisos.get(), prova.foto(2).center());
        for passo in 0..10 {
            prova.passar_no_ponto(meio + point(px(passo as f32), px(0.0)));
        }
        assert_eq!(prova.avisos.get(), antes, "{vista:?}");
    }
}

#[gpui::test]
fn o_segundo_clique_nao_age_no_item_que_tomou_o_lugar_do_primeiro(cx: &mut TestAppContext) {
    for trocar in TROCAS {
        let mut prova = provar(cx, 300);
        prova.passar_em(2);
        let foto = prova.foto(2);
        so_o_clique(prova.cx, na_estrela(foto), 1);
        trocar(&mut prova);
        prova.cx.run_until_parked();
        so_o_clique(prova.cx, na_estrela(foto), 2);
        so_o_clique(prova.cx, foto.center(), 2);
        assert_eq!(prova.fatos.fatos(), ["favorito 2"]);
        clicar_em(prova.cx, na_estrela(foto), 2);
        assert_eq!(prova.fatos.fatos().len(), 3);
        clicar_em(prova.cx, foto.center(), 2);
        assert_eq!(prova.fatos.fatos()[3], "abriu 2");
    }
}

#[gpui::test]
fn enter_repetido_na_acao_age_uma_vez_so(cx: &mut TestAppContext) {
    for trocar in TROCAS {
        let mut prova = provar(cx, 300);
        teclar(prova.cx, "right right tab enter");
        trocar(&mut prova);
        teclar(prova.cx, "enter enter");
        let fatos = prova.fatos.fatos();
        let da_acao = fatos.iter().filter(|fato| fato.starts_with("favorito"));
        assert_eq!(da_acao.collect::<Vec<_>>(), ["favorito 1"]);
    }
}
