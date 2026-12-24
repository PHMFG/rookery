use std::sync::Arc;

use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, Modifiers, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{Acervo, EventoDoMosaico, ItensArrastados, Mosaico, Quadro, Selecao};

use crate::support::{Diario, arvore, lugar, montar, teclar};

const TOTAL: usize = 100_000;
const PASSO: f32 = 196.0;
const CMD: Modifiers = Modifiers {
    platform: true,
    ..SEM_TECLA
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..SEM_TECLA
};
const SEM_TECLA: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};

struct Quadrados;

impl Acervo for Quadrados {
    fn total(&self) -> usize {
        TOTAL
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

    fn nome(&self, indice: usize) -> String {
        format!("foto {indice}")
    }
}

fn com_mosaico(cx: &mut TestAppContext) -> (Entity<Mosaico>, Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let (fatos, soltos) = (diario.clone(), diario.clone());
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Quadrados), cx));
        cx.subscribe(&mosaico, move |_, evento, _| match evento {
            EventoDoMosaico::MudouSelecao => {}
            EventoDoMosaico::Abriu(indice) => diario.anotar(format!("abriu {indice}")),
            EventoDoMosaico::PediuPrevia(indice) => diario.anotar(format!("prévia {indice}")),
            EventoDoMosaico::PediuMenu(_) => diario.anotar("menu"),
        })
        .detach();
        mosaico.focus_handle(cx).focus(janela, cx);
        guardado = Some(mosaico.clone());
        Box::new(move |_, _| {
            let soltos = soltos.clone();
            div()
                .flex()
                .child(
                    div()
                        .debug_selector(|| "mosaico".into())
                        .w(px(600.0))
                        .h(px(400.0))
                        .child(mosaico.clone()),
                )
                .child(
                    div()
                        .debug_selector(|| "pasta".into())
                        .size(px(100.0))
                        .on_drop(move |itens: &ItensArrastados, _, _| {
                            soltos.anotar(format!("soltou {}", itens.0.quantos()));
                        }),
                )
        })
    });
    (guardado.expect("o mosaico foi montado"), fatos, cx)
}

fn item(cx: &mut VisualTestContext, coluna: u8, linha: u8) -> Point<Pixels> {
    let meio = |posicao: u8| px(12.0 + 92.0 + PASSO * f32::from(posicao));
    lugar(cx, "mosaico").origin + point(meio(coluna), meio(linha))
}

fn clicar_no(cx: &mut VisualTestContext, coluna: u8, linha: u8, teclas: Modifiers) {
    let ponto = item(cx, coluna, linha);
    cx.simulate_click(ponto, teclas);
}

fn escolhidos(mosaico: &Entity<Mosaico>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| mosaico.read(cx).selecao().indices().take(20).collect())
}

#[gpui::test]
fn clique_escolhe_cmd_soma_e_tira_e_shift_estende(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    clicar_no(cx, 1, 0, SEM_TECLA);
    assert_eq!(escolhidos(&mosaico, cx), [1]);
    clicar_no(cx, 0, 1, CMD);
    assert_eq!(escolhidos(&mosaico, cx), [1, 3]);
    clicar_no(cx, 2, 1, SHIFT);
    assert_eq!(escolhidos(&mosaico, cx), [1, 3, 4, 5]);
    clicar_no(cx, 1, 1, CMD);
    assert_eq!(escolhidos(&mosaico, cx), [1, 3, 5]);
    clicar_no(cx, 2, 0, SEM_TECLA);
    assert_eq!(escolhidos(&mosaico, cx), [2]);
}

#[gpui::test]
fn clique_no_vao_limpa_a_selecao(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    clicar_no(cx, 0, 0, SEM_TECLA);
    let vao = lugar(cx, "mosaico").origin + point(px(4.0), px(4.0));
    cx.simulate_click(vao, CMD);
    assert_eq!(escolhidos(&mosaico, cx), [0]);
    cx.simulate_click(vao, SEM_TECLA);
    assert!(escolhidos(&mosaico, cx).is_empty());
}

#[gpui::test]
fn setas_andam_e_shift_estende_sem_o_mouse(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    teclar(cx, "down");
    assert_eq!(escolhidos(&mosaico, cx), [0]);
    teclar(cx, "right down");
    assert_eq!(escolhidos(&mosaico, cx), [4]);
    teclar(cx, "shift-right shift-down");
    assert_eq!(escolhidos(&mosaico, cx), [4, 5, 6, 7, 8]);
    teclar(cx, "left up up up");
    assert_eq!(escolhidos(&mosaico, cx), [1]);
}

#[gpui::test]
fn a_tela_acompanha_o_item_em_foco(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    let rolagem = |cx: &mut VisualTestContext| cx.update(|_, cx| mosaico.read(cx).rolagem());
    teclar(cx, "home down down down");
    assert_eq!(rolagem(cx), 396.0);
    teclar(cx, "up");
    assert_eq!(rolagem(cx), 392.0);
    teclar(cx, "end");
    let maxima = cx.update(|_, cx| mosaico.read(cx).rolagem_maxima());
    assert_eq!(rolagem(cx), maxima);
    assert_eq!(escolhidos(&mosaico, cx), [TOTAL - 1]);
    teclar(cx, "home");
    assert_eq!(rolagem(cx), 0.0);
}

#[gpui::test]
fn enter_e_dois_cliques_abrem_e_espaco_pede_a_previa(cx: &mut TestAppContext) {
    let (_, fatos, cx) = com_mosaico(cx);
    teclar(cx, "right right enter space");
    assert_eq!(fatos.fatos(), ["abriu 1", "prévia 1"]);
    let position = item(cx, 2, 1);
    cx.simulate_click(position, SEM_TECLA);
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: SEM_TECLA,
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    assert_eq!(fatos.fatos(), ["abriu 1", "prévia 1", "abriu 5"]);
}

#[gpui::test]
fn cmd_a_escolhe_tudo_e_esc_limpa(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    teclar(cx, "cmd-a");
    let (quantos, faixas) = cx.update(|_, cx| {
        let selecao = mosaico.read(cx).selecao();
        (selecao.quantos(), selecao.faixas().len())
    });
    assert_eq!((quantos, faixas), (TOTAL, 1));
    teclar(cx, "escape");
    assert!(cx.update(|_, cx| mosaico.read(cx).selecao().vazia()));
}

#[gpui::test]
fn arrastar_um_escolhido_leva_todos_e_nao_muda_a_selecao(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    clicar_no(cx, 0, 0, SEM_TECLA);
    clicar_no(cx, 2, 0, SHIFT);
    let (inicio, fim) = (item(cx, 1, 0), lugar(cx, "pasta").center());
    cx.simulate_mouse_down(inicio, MouseButton::Left, SEM_TECLA);
    cx.simulate_mouse_move(
        inicio + point(px(9.0), px(0.0)),
        MouseButton::Left,
        SEM_TECLA,
    );
    cx.simulate_mouse_move(fim, MouseButton::Left, SEM_TECLA);
    cx.simulate_mouse_up(fim, MouseButton::Left, SEM_TECLA);
    assert_eq!(fatos.fatos(), ["soltou 3"]);
    assert_eq!(escolhidos(&mosaico, cx), [0, 1, 2]);
}

#[gpui::test]
fn arrastar_um_que_nao_estava_escolhido_leva_so_ele(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    clicar_no(cx, 0, 0, SEM_TECLA);
    let (inicio, fim) = (item(cx, 1, 1), lugar(cx, "pasta").center());
    cx.simulate_mouse_down(inicio, MouseButton::Left, SEM_TECLA);
    cx.simulate_mouse_move(
        inicio + point(px(9.0), px(0.0)),
        MouseButton::Left,
        SEM_TECLA,
    );
    cx.simulate_mouse_move(fim, MouseButton::Left, SEM_TECLA);
    cx.simulate_mouse_up(fim, MouseButton::Left, SEM_TECLA);
    assert_eq!(fatos.fatos(), ["soltou 1"]);
    assert_eq!(escolhidos(&mosaico, cx), [4]);
}

#[gpui::test]
fn botao_direito_escolhe_o_item_e_pede_o_menu(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    let ponto = item(cx, 1, 0);
    cx.simulate_mouse_down(ponto, MouseButton::Right, SEM_TECLA);
    assert_eq!(fatos.fatos(), ["menu"]);
    assert_eq!(escolhidos(&mosaico, cx), [1]);
}

#[gpui::test]
fn leitor_de_tela_recebe_so_os_itens_a_vista(cx: &mut TestAppContext) {
    let (_, _, cx) = com_mosaico(cx);
    teclar(cx, "right right");
    let arvore = arvore(cx);
    arvore.no("ListBox", "Itens");
    let itens = arvore
        .nos()
        .iter()
        .filter(|no| no.papel() == "ListBoxOption")
        .count();
    assert_eq!(itens, 6);
    assert_eq!(arvore.nome_em_foco(), "foto 1");
    assert!(arvore.no("ListBoxOption", "foto 1").escolhido());
    assert!(!arvore.no("ListBoxOption", "foto 0").escolhido());
    assert!(arvore.no("ListBoxOption", "foto 0").aceita("Click"));
}

#[gpui::test]
fn trocar_a_selecao_por_fora_leva_o_foco_ao_primeiro(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    cx.update(|_, cx| {
        mosaico.update(cx, |mosaico, cx| {
            mosaico.trocar_selecao(Selecao::da_faixa(3..5), cx);
        });
    });
    teclar(cx, "enter");
    assert_eq!(fatos.fatos(), ["abriu 3"]);
}
