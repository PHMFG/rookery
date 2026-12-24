use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::{
    AppContext, Entity, InteractiveElement, Modifiers, ParentElement, Pixels, Point, ScrollDelta,
    ScrollEvent, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::duration;
use rookery_ui::{Botao, Entrada, Estado, Icone, ItemDeMenu, Menu, Movimento, trocar_movimento};

use crate::support::{
    Diario, arvore, clicar, com_movimento, lugar, montar, passar, quadros_pedidos, teclar,
};

const PONTO: Point<Pixels> = Point {
    x: px(300.0),
    y: px(100.0),
};
const NO_PRIMEIRO: Point<Pixels> = Point {
    x: px(320.0),
    y: px(119.0),
};

type Riscos = BTreeSet<[i32; 4]>;

struct Cena<'a> {
    menu: Entity<Menu>,
    diario: Diario,
    cx: &'a mut VisualTestContext,
}

fn com_icone(nome: &'static str, diario: &Diario) -> ItemDeMenu {
    ItemDeMenu::novo(nome)
        .icone(Icone::Pasta)
        .ao_escolher(diario.ao_agir(nome))
}

fn cena(cx: &mut TestAppContext, entradas: impl FnOnce(&Diario) -> Vec<Entrada>) -> Cena<'_> {
    let diario = Diario::default();
    let itens = entradas(&diario);
    let ao_clicar = Rc::new(diario.ao_clicar("clicou embaixo"));
    let mut guardado = None;
    let cx = montar(cx, |_, cx| {
        let menu = cx.new(|cx| Menu::novo("Ações", itens, cx));
        guardado = Some(menu.clone());
        Box::new(move |_, _| {
            let ao_clicar = Rc::clone(&ao_clicar);
            div()
                .size_full()
                .child(
                    div()
                        .debug_selector(|| "embaixo".into())
                        .absolute()
                        .left(PONTO.x)
                        .top(PONTO.y)
                        .child(
                            Botao::novo("embaixo", "Embaixo")
                                .ao_clicar(move |clique, janela, cx| ao_clicar(clique, janela, cx)),
                        ),
                )
                .child(menu.clone())
        })
    });
    com_movimento(cx);
    teclar(cx, "tab");
    Cena {
        menu: guardado.expect("o menu foi montado"),
        diario,
        cx,
    }
}

fn curta(diario: &Diario) -> Vec<Entrada> {
    vec![
        com_icone("Abrir", diario).into(),
        com_icone("Mover para", diario)
            .submenu([
                com_icone("Entrada", diario).into(),
                Entrada::Divisor,
                com_icone("Arquivo", diario).into(),
            ])
            .into(),
        Entrada::Divisor,
        com_icone("Favorito", diario).marcado(Estado::Ativo).into(),
    ]
}

fn comprida(diario: &Diario) -> Vec<Entrada> {
    (0..80)
        .flat_map(|_| [com_icone("Pasta", diario).into(), Entrada::Divisor])
        .collect()
}

impl Cena<'_> {
    fn abrir(&mut self) {
        let menu = self.menu.clone();
        self.cx.update(|janela, cx| {
            menu.update(cx, |menu, cx| menu.abrir_em(PONTO, janela, cx));
        });
        self.cx.run_until_parked();
    }

    fn fechar(&mut self) {
        let menu = self.menu.clone();
        self.cx.update(|janela, cx| {
            menu.update(cx, |menu, cx| menu.fechar(janela, cx));
        });
        self.cx.run_until_parked();
    }

    fn abrir_por_inteiro(&mut self) {
        self.abrir();
        passar(self.cx, duration::SWAP * 2);
    }

    fn aberto(&mut self) -> bool {
        let menu = self.menu.clone();
        self.cx.update(|_, cx| menu.read(cx).aberto())
    }

    fn riscos(&mut self) -> Riscos {
        self.cx.update(|janela, _| {
            let escala = janela.scale_factor();
            janela
                .painted_quads()
                .into_iter()
                .map(|peca| {
                    let (lugar, tamanho) = (peca.bounds.origin, peca.bounds.size);
                    [lugar.x, lugar.y, tamanho.width, tamanho.height]
                        .map(|medida| (f64::from(medida) / f64::from(escala)).round() as i32)
                })
                .filter(|[_, _, largura, altura]| *altura == 1 && *largura > 100)
                .collect()
        })
    }

    fn terminar(&mut self) {
        passar(self.cx, duration::RESPONSE + duration::BEAT);
    }
}

#[gpui::test]
fn o_menu_fecha_no_instante_e_so_a_imagem_demora(cx: &mut TestAppContext) {
    let mut cena = cena(cx, curta);
    cena.abrir_por_inteiro();
    cena.cx.simulate_click(NO_PRIMEIRO, Modifiers::default());
    assert!(!cena.aberto());
    assert_eq!(cena.diario.fatos(), ["Abrir"]);
    assert_eq!(arvore(cena.cx).nome_em_foco(), "Embaixo");
    assert!(!cena.riscos().is_empty(), "a imagem ainda está saindo");
    assert!(quadros_pedidos(cena.cx) > 0);
    cena.terminar();
    assert!(cena.riscos().is_empty());
    assert_eq!(quadros_pedidos(cena.cx), 0);
}

#[gpui::test]
fn o_que_esta_saindo_nao_recebe_clique_tecla_nem_leitor_de_tela(cx: &mut TestAppContext) {
    let mut cena = cena(cx, curta);
    cena.abrir_por_inteiro();
    teclar(cena.cx, "down");
    cena.fechar();
    let saindo = arvore(cena.cx);
    for (papel, nome) in [("Menu", "Ações"), ("MenuItem", "Abrir")] {
        assert!(saindo.achar(papel, nome).is_none(), "{papel} {nome}");
    }
    clicar(cena.cx, "embaixo");
    assert_eq!(cena.diario.fatos(), ["clicou embaixo"]);
    teclar(cena.cx, "enter");
    assert_eq!(cena.diario.fatos(), ["clicou embaixo", "clicou embaixo"]);
    assert!(!cena.riscos().is_empty(), "a imagem ainda está saindo");
}

#[gpui::test]
fn abrir_durante_a_saida_mostra_um_menu_so_e_ele_fica(cx: &mut TestAppContext) {
    let mut cena = cena(cx, curta);
    cena.abrir_por_inteiro();
    let inteiro = cena.riscos();
    cena.fechar();
    passar(cena.cx, duration::BEAT);
    cena.abrir();
    assert!(cena.aberto());
    let menus = arvore(cena.cx)
        .nos()
        .into_iter()
        .filter(|no| no.papel() == "Menu")
        .count();
    assert_eq!(menus, 1);
    assert!(cena.riscos().is_empty(), "a abertura começa sem linhas");
    passar(cena.cx, duration::SWAP * 2);
    assert!(cena.aberto());
    assert_eq!(cena.riscos(), inteiro);
    teclar(cena.cx, "escape");
    assert_eq!(arvore(cena.cx).nome_em_foco(), "Embaixo");
}

#[gpui::test]
fn o_submenu_sai_junto_e_nada_troca_de_lugar(cx: &mut TestAppContext) {
    let mut cena = cena(cx, curta);
    cena.abrir_por_inteiro();
    let sem_submenu = cena.riscos();
    teclar(cena.cx, "down down right");
    passar(cena.cx, duration::RESPONSE);
    let abertos = cena.riscos();
    assert!(abertos.len() > sem_submenu.len());
    cena.fechar();
    let saindo = cena.riscos();
    assert!(saindo.is_subset(&abertos));
    assert!(!saindo.is_subset(&sem_submenu), "o submenu também sai");
    assert!(!saindo.is_disjoint(&sem_submenu));
    assert!(arvore(cena.cx).achar("Menu", "Mover para").is_none());
    cena.terminar();
    assert!(cena.riscos().is_empty());
}

#[gpui::test]
fn o_menu_rolado_sai_na_mesma_altura_mesmo_se_as_entradas_mudarem(cx: &mut TestAppContext) {
    let mut cena = cena(cx, comprida);
    cena.abrir_por_inteiro();
    let no_topo = cena.riscos();
    cena.cx.simulate_event(ScrollEvent {
        position: NO_PRIMEIRO,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-100.0))),
        ..ScrollEvent::default()
    });
    let rolado = cena.riscos();
    assert_ne!(rolado, no_topo);
    let menu = cena.menu.clone();
    cena.fechar();
    cena.cx.update(|_, cx| {
        menu.update(cx, |menu, cx| {
            menu.trocar_entradas([ItemDeMenu::novo("Outra").into()], cx);
        });
    });
    cena.cx.run_until_parked();
    let saindo = cena.riscos();
    assert!(!saindo.is_empty());
    assert!(saindo.is_subset(&rolado));
}

#[gpui::test]
fn com_movimento_reduzido_o_menu_some_de_uma_vez(cx: &mut TestAppContext) {
    let mut cena = cena(cx, curta);
    cena.abrir_por_inteiro();
    cena.cx
        .update(|_, cx| trocar_movimento(cx, Movimento::Reduzido));
    cena.fechar();
    assert!(cena.riscos().is_empty());
    assert_eq!(quadros_pedidos(cena.cx), 0);
    lugar(cena.cx, "embaixo");
}
