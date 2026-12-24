use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{Acervo, ColunaDaLista, Mosaico, Quadro, Selecao, Vista};

use crate::support::{arvore, lugar, montar_sem_leitor, teclar};

const TOTAL: usize = 100_000;
const CABECALHO: Pixels = px(28.0);
const LINHA: f64 = 36.0;

#[derive(Default)]
struct Ficha {
    pedidos: Arc<AtomicUsize>,
}

impl Acervo for Ficha {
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

    fn selo(&self, _indice: usize) -> Option<String> {
        Some("3D".to_owned())
    }

    fn dado(&self, indice: usize, coluna: usize) -> String {
        self.pedidos.fetch_add(1, Ordering::Relaxed);
        match coluna {
            0 => "PNG".to_owned(),
            1 if indice == 1 => String::new(),
            _ => format!("{indice} KB"),
        }
    }
}

fn em_lista(cx: &mut TestAppContext) -> (Entity<Mosaico>, &mut VisualTestContext) {
    let (mosaico, cx) = com_ficha(cx, Ficha::default());
    cx.simulate_accessibility_activation();
    (mosaico, cx)
}

fn com_ficha(cx: &mut TestAppContext, ficha: Ficha) -> (Entity<Mosaico>, &mut VisualTestContext) {
    let mut guardado = None;
    let cx = montar_sem_leitor(cx, |janela, cx| {
        let mosaico = cx.new(|cx| {
            let mut mosaico = Mosaico::novo(Arc::new(ficha), cx);
            mosaico.mostrar_colunas(
                [
                    ColunaDaLista::nova("Formato", 80.0),
                    ColunaDaLista::nova("Tamanho", 80.0).numero(),
                ],
                cx,
            );
            mosaico.trocar_vista(Vista::Lista, cx);
            mosaico
        });
        mosaico.focus_handle(cx).focus(janela, cx);
        guardado = Some(mosaico.clone());
        Box::new(move |_, _| {
            div()
                .debug_selector(|| "mosaico".into())
                .w(px(600.0))
                .h(px(400.0))
                .child(mosaico.clone())
        })
    });
    (guardado.expect("o mosaico foi montado"), cx)
}

fn mudar(
    mosaico: &Entity<Mosaico>,
    cx: &mut VisualTestContext,
    mudanca: impl FnOnce(&mut Mosaico, &mut Context<Mosaico>),
) {
    cx.update(|_, cx| mosaico.update(cx, mudanca));
    cx.run_until_parked();
}

fn no_cabecalho(cx: &mut VisualTestContext) -> Point<Pixels> {
    lugar(cx, "mosaico").origin + point(px(100.0), CABECALHO / 2.0)
}

fn escolhidos(mosaico: &Entity<Mosaico>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| mosaico.read(cx).selecao().indices().collect())
}

#[gpui::test]
fn as_linhas_comecam_e_terminam_fora_do_cabecalho(cx: &mut TestAppContext) {
    let (mosaico, cx) = em_lista(cx);
    let area = lugar(cx, "mosaico");
    let primeira = cx.update(|_, cx| mosaico.read(cx).foto(0));
    let primeira = primeira.expect("a primeira linha está na tela").origem();
    assert_eq!(primeira.center().y, area.top() + CABECALHO + px(18.0));
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.rolar_ate(f64::MAX, cx);
    });
    let ultima = cx.update(|_, cx| mosaico.read(cx).foto(TOTAL - 1));
    let ultima = ultima.expect("a última linha está na tela").origem();
    assert!(ultima.bottom() <= area.bottom());
}

#[gpui::test]
fn o_cabecalho_nao_entrega_o_clique_a_linha_debaixo_dele(cx: &mut TestAppContext) {
    let (mosaico, cx) = em_lista(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.rolar_ate(100.0 * LINHA, cx);
        mosaico.trocar_selecao(Selecao::so(3), cx);
    });
    let ponto = no_cabecalho(cx);
    cx.simulate_click(ponto, Modifiers::default());
    assert_eq!(escolhidos(&mosaico, cx), [3]);
    cx.simulate_click(ponto + point(px(0.0), CABECALHO), Modifiers::default());
    let abaixo = escolhidos(&mosaico, cx);
    assert!(abaixo == [99] || abaixo == [100], "{abaixo:?}");
}

#[gpui::test]
fn o_leitor_de_tela_diz_cada_dado_com_o_nome_da_coluna(cx: &mut TestAppContext) {
    let (mosaico, cx) = em_lista(cx);
    let antes = arvore(cx);
    let descricao = |nome: &str| antes.no("ListBoxOption", nome).descricao().to_owned();
    assert_eq!(descricao("Item 3"), "Formato: PNG, Tamanho: 2 KB");
    assert_eq!(descricao("Item 2"), "Formato: PNG", "dado vazio não é dito");
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.mostrar_colunas([], cx);
    });
    assert_eq!(arvore(cx).no("ListBoxOption", "Item 3").descricao(), "");
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx);
    });
    assert_eq!(arvore(cx).no("ListBoxOption", "Item 3").descricao(), "3D");
}

#[gpui::test]
fn a_tecla_leva_a_linha_para_baixo_do_cabecalho(cx: &mut TestAppContext) {
    let (mosaico, cx) = em_lista(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.rolar_ate(200.0 * LINHA, cx);
        mosaico.trocar_selecao(Selecao::so(200), cx);
    });
    teclar(cx, "up up up up");
    assert_eq!(escolhidos(&mosaico, cx), [196]);
    let foto = cx.update(|_, cx| mosaico.read(cx).foto(196));
    let foto = foto.expect("a linha em foco está na tela").origem();
    assert!(foto.top() >= lugar(cx, "mosaico").top() + CABECALHO);
}

#[gpui::test]
fn cada_dado_e_pedido_uma_vez_por_desenho(cx: &mut TestAppContext) {
    let pedidos = Arc::new(AtomicUsize::new(0));
    let ficha = Ficha {
        pedidos: Arc::clone(&pedidos),
    };
    let (mosaico, cx) = com_ficha(cx, ficha);
    let por_linha = |larga: f32, cx: &mut VisualTestContext| {
        mudar(&mosaico, cx, |mosaico, cx| {
            let colunas = [("Formato", 80.0), ("Tamanho", larga)];
            let colunas = colunas.map(|(nome, largura)| ColunaDaLista::nova(nome, largura));
            mosaico.mostrar_colunas(colunas, cx);
        });
        pedidos.store(0, Ordering::Relaxed);
        mudar(&mosaico, cx, |_, cx| cx.notify());
        let linhas = cx.update(|_, cx| mosaico.read(cx).contagem().visiveis);
        pedidos.load(Ordering::Relaxed) as f32 / linhas as f32
    };
    assert_eq!(por_linha(80.0, cx), 2.0);
    assert_eq!(por_linha(4000.0, cx), 1.0, "a segunda não coube");
    cx.simulate_accessibility_activation();
    assert_eq!(por_linha(4000.0, cx), 2.0);
    let arvore = arvore(cx);
    let item = arvore.no("ListBoxOption", "Item 3");
    assert_eq!(item.descricao(), "Formato: PNG, Tamanho: 2 KB");
}

#[gpui::test]
fn tirar_as_colunas_no_fim_da_lista_nao_passa_do_fim(cx: &mut TestAppContext) {
    let (mosaico, cx) = em_lista(cx);
    mudar(&mosaico, cx, |mosaico, cx| mosaico.rolar_ate(f64::MAX, cx));
    mudar(&mosaico, cx, |mosaico, cx| mosaico.mostrar_colunas([], cx));
    let (rolagem, maxima) = cx.update(|_, cx| {
        let mosaico = mosaico.read(cx);
        (mosaico.rolagem(), mosaico.rolagem_maxima())
    });
    assert_eq!(rolagem, maxima);
}

#[gpui::test]
fn com_o_cabecalho_o_retangulo_escolhe_as_linhas_que_toca(cx: &mut TestAppContext) {
    let (mosaico, cx) = em_lista(cx);
    let canto = lugar(cx, "mosaico").origin;
    for primeira in [1, 101] {
        mudar(&mosaico, cx, |mosaico, cx| {
            mosaico.rolar_ate((primeira - 1) as f64 * LINHA, cx);
        });
        let na_linha = |indice: usize, x: f32, cx: &mut VisualTestContext| {
            let foto = cx.update(|_, cx| mosaico.read(cx).foto(indice));
            let foto = foto.expect("a linha está na tela").origem();
            point(canto.x + px(x), foto.center().y)
        };
        let (de, ate) = (
            na_linha(primeira, 5.0, cx),
            na_linha(primeira + 2, 300.0, cx),
        );
        cx.simulate_mouse_down(de, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(ate, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(ate, MouseButton::Left, Modifiers::default());
        let tocadas: Vec<usize> = (primeira..=primeira + 2).collect();
        assert_eq!(escolhidos(&mosaico, cx), tocadas);
    }
}
