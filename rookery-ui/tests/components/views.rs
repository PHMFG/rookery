use std::sync::Arc;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Pixels, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{Acervo, EventoDoMosaico, Legenda, Mosaico, Previa, Quadro, Selecao, Vista};

use crate::support::{Diario, arvore, lugar, montar, teclar};

const TOTAL: usize = 100_000;
const VAO: Pixels = px(12.0);
const PROPORCOES: [f32; 5] = [0.4, 1.0, 1.7, 0.75, 3.0];
const VOLTAS: [Vista; 4] = [Vista::Grade, Vista::Lista, Vista::Grade, Vista::Mosaico];

struct Variados;

impl Acervo for Variados {
    fn total(&self) -> usize {
        TOTAL
    }

    fn quadro(&self, indice: usize) -> Quadro {
        Quadro {
            largura: 1.0,
            altura: PROPORCOES[indice % PROPORCOES.len()],
            cor: neutral::N300,
        }
    }

    fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }
}

fn com_mosaico(cx: &mut TestAppContext) -> (Entity<Mosaico>, &mut VisualTestContext) {
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Variados), cx));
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

fn a_vista(mosaico: &Entity<Mosaico>, cx: &mut VisualTestContext) -> Vec<(usize, Bounds<Pixels>)> {
    let quantos = cx.update(|_, cx| mosaico.read(cx).contagem().visiveis);
    let achados: Vec<_> = cx.update(|_, cx| {
        let mosaico = mosaico.read(cx);
        (0..TOTAL)
            .filter_map(|indice| Some((indice, mosaico.foto(indice)?.origem())))
            .take(quantos)
            .collect()
    });
    achados
}

#[gpui::test]
fn trocar_de_vista_muitas_vezes_mantem_a_selecao_e_o_ponto_da_rolagem(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    let selecao = Selecao::da_faixa(40..90);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.rolar_ate(3_000_007.0, cx);
        mosaico.trocar_selecao(selecao.clone(), cx);
    });
    let (primeiro, _) = a_vista(&mosaico, cx)[0];
    for vista in VOLTAS.iter().cycle().take(VOLTAS.len() * 5) {
        mudar(&mosaico, cx, |mosaico, cx| mosaico.trocar_vista(*vista, cx));
        let visiveis = a_vista(&mosaico, cx);
        assert!(
            visiveis.iter().any(|(indice, _)| *indice == primeiro),
            "{vista:?} perdeu o item {primeiro}"
        );
        let rolagem = cx.update(|_, cx| mosaico.read(cx).rolagem());
        if *vista == Vista::Mosaico {
            assert!((rolagem - 3_000_007.0).abs() < 0.01, "parou em {rolagem}");
        }
    }
    assert_eq!(
        cx.update(|_, cx| mosaico.read(cx).selecao().clone()),
        selecao
    );
}

#[gpui::test]
fn rolar_depois_de_trocar_de_vista_vale_mais_que_o_ponto_guardado(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    mudar(&mosaico, cx, |mosaico, cx| mosaico.rolar_ate(9_000.0, cx));
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx)
    });
    mudar(&mosaico, cx, |mosaico, cx| mosaico.rolar_ate(500_000.0, cx));
    let (primeiro, _) = a_vista(&mosaico, cx)[0];
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Lista, cx)
    });
    let no_topo = a_vista(&mosaico, cx);
    assert!(no_topo[..2].iter().any(|(indice, _)| *indice == primeiro));
}

#[gpui::test]
fn rolar_antes_do_desenho_da_troca_nao_volta_ao_comeco(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    let trocas: [fn(&mut Mosaico, &mut Context<Mosaico>); 2] = [
        |mosaico, cx| mosaico.trocar_coluna(240.0, cx),
        |mosaico, cx| mosaico.trocar_vista(Vista::Grade, cx),
    ];
    for trocar in trocas {
        mudar(&mosaico, cx, |mosaico, cx| {
            mosaico.rolar_ate(5_000.0, cx);
        });
        let (primeiro, _) = a_vista(&mosaico, cx)[0];
        mudar(&mosaico, cx, |mosaico, cx| {
            trocar(mosaico, cx);
            mosaico.rolar_ate(mosaico.rolagem() + 40.0, cx);
        });
        let visiveis = a_vista(&mosaico, cx);
        assert!(visiveis.iter().any(|(indice, _)| *indice == primeiro));
    }
}

#[gpui::test]
fn no_comeco_trocar_de_vista_continua_no_comeco(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    for vista in VOLTAS {
        mudar(&mosaico, cx, |mosaico, cx| mosaico.trocar_vista(vista, cx));
        assert_eq!(cx.update(|_, cx| mosaico.read(cx).rolagem()), 0.0);
    }
}

#[gpui::test]
fn na_grade_todo_quadro_tem_o_mesmo_tamanho_e_nao_ha_buraco(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx)
    });
    let maxima = cx.update(|_, cx| mosaico.read(cx).rolagem_maxima());
    for posicao in [0.0, 1_234.0, maxima / 2.0, maxima] {
        mudar(&mosaico, cx, |mosaico, cx| mosaico.rolar_ate(posicao, cx));
        let visiveis = a_vista(&mosaico, cx);
        let lado = visiveis[0].1.size;
        assert_eq!(lado.width, lado.height);
        assert!(visiveis.iter().all(|(_, quadro)| quadro.size == lado));
        let primeiro = visiveis[0].0;
        let seguidos = (primeiro..)
            .zip(&visiveis)
            .all(|(esperado, (indice, _))| esperado == *indice);
        assert!(seguidos, "faltou item em {posicao}: {visiveis:?}");
        let ultimo = visiveis[visiveis.len() - 1];
        let fim_da_tela = lugar(cx, "mosaico").bottom();
        assert!(ultimo.0 == TOTAL - 1 || ultimo.1.bottom() + VAO >= fim_da_tela);
    }
}

#[gpui::test]
fn na_grade_as_setas_andam_por_linha_e_por_coluna(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx)
    });
    teclar(cx, "home right down down left");
    let escolhido = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| mosaico.read(cx).selecao().indices().collect::<Vec<_>>())
    };
    assert_eq!(escolhido(cx), [6]);
    let segundo = lugar(cx, "mosaico").origin + point(px(300.0), px(100.0));
    mudar(&mosaico, cx, |mosaico, cx| mosaico.rolar_ate(0.0, cx));
    cx.simulate_click(segundo, Modifiers::default());
    assert_eq!(escolhido(cx), [1]);
}

#[gpui::test]
fn na_grade_a_legenda_abre_espaco_e_o_leitor_de_tela_diz_os_itens(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx);
        mosaico.mostrar_legendas(Legenda::Visivel, cx);
    });
    let visiveis = a_vista(&mosaico, cx);
    let (de_cima, de_baixo) = (visiveis[0].1, visiveis[3].1);
    assert_eq!(de_baixo.top() - de_cima.bottom(), px(12.0 + 4.0 + 16.0));
    let arvore = arvore(cx);
    assert!(arvore.no("ListBoxOption", "Item 2").aceita("Click"));
}

#[gpui::test]
fn na_grade_o_retangulo_escolhe_so_os_quadros_que_toca(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx);
        mosaico.mostrar_legendas(Legenda::Visivel, cx);
    });
    let visiveis = a_vista(&mosaico, cx);
    let (primeiro, ultimo) = (visiveis[0].1, visiveis[4].1);
    let sem_teclas = Modifiers::default();
    let vao = primeiro.origin - point(px(6.0), px(6.0));
    cx.simulate_mouse_down(vao, MouseButton::Left, sem_teclas);
    cx.simulate_mouse_move(ultimo.center(), MouseButton::Left, sem_teclas);
    cx.simulate_mouse_up(ultimo.center(), MouseButton::Left, sem_teclas);
    let tocados: Vec<usize> = visiveis
        .iter()
        .filter(|(_, foto)| foto.left() < ultimo.center().x && foto.top() < ultimo.center().y)
        .map(|(indice, _)| *indice)
        .collect();
    let escolhidos: Vec<usize> = cx.update(|_, cx| mosaico.read(cx).selecao().indices().collect());
    assert_eq!(escolhidos, tocados);
    assert_eq!(escolhidos, [0, 1, 3, 4]);
}

#[gpui::test]
fn na_grade_espaco_abre_a_previa_do_quadro_e_fechar_devolve_o_foco(cx: &mut TestAppContext) {
    let (mosaico, cx) = com_mosaico(cx);
    mudar(&mosaico, cx, |mosaico, cx| {
        mosaico.trocar_vista(Vista::Grade, cx)
    });
    let diario = Diario::default();
    let pedidos = diario.clone();
    let previa = cx.update(|_, cx| {
        cx.subscribe(&mosaico, move |_, evento, _| {
            if let EventoDoMosaico::PediuPrevia(indice) = evento {
                diario.anotar(indice.to_string());
            }
        })
        .detach();
        cx.new(Previa::nova)
    });
    teclar(cx, "home right down space");
    assert_eq!(pedidos.fatos(), ["4"]);
    cx.update(|janela, cx| {
        let foto = mosaico.read(cx).foto(4).expect("o quadro está na tela");
        assert_eq!(foto.origem().size.width, foto.origem().size.height);
        previa.update(cx, |previa, cx| previa.abrir(foto, janela, cx));
        assert!(!mosaico.focus_handle(cx).is_focused(janela));
        previa.update(cx, |previa, cx| previa.fechar(janela, cx));
        assert!(mosaico.focus_handle(cx).is_focused(janela));
    });
}
