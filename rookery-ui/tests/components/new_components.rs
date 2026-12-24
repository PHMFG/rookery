use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, Modifiers, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::Color;
use rookery_ui::{
    AmostraDeCor, AreaDeTexto, BarraDeRolagem, Deslizante, EventoDoCampo, Medidor, Paleta, Rolagem,
    acoes,
};

use crate::support::{Diario, arvore, clicar, desenhar, guardar, lugar, montar, teclar};

fn com_area(cx: &mut TestAppContext) -> (Entity<AreaDeTexto>, Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardada = None;
    let cx = montar(cx, |janela, cx| {
        let area = cx.new(|cx| AreaDeTexto::nova("Notas", cx).linhas(2, 4));
        cx.subscribe(&area, move |_, evento, _| {
            if *evento == EventoDoCampo::Confirmou {
                diario.anotar("confirmou");
            }
        })
        .detach();
        area.focus_handle(cx).focus(janela, cx);
        guardada = Some(area.clone());
        Box::new(move |_, _| {
            div()
                .w(px(200.0))
                .debug_selector(|| "area".into())
                .child(area.clone())
        })
    });
    (guardada.expect("a área foi montada"), fatos, cx)
}

fn texto(area: &Entity<AreaDeTexto>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| area.read(cx).texto(cx).to_owned())
}

#[gpui::test]
fn enter_quebra_a_linha_e_cmd_enter_confirma(cx: &mut TestAppContext) {
    let (area, fatos, cx) = com_area(cx);
    cx.simulate_input("um");
    teclar(cx, "enter");
    cx.simulate_input("dois");
    assert_eq!(texto(&area, cx), "um\ndois");
    assert!(fatos.fatos().is_empty());
    teclar(cx, "cmd-enter");
    assert_eq!(fatos.fatos(), ["confirmou"]);
    assert_eq!(texto(&area, cx), "um\ndois");
}

#[gpui::test]
fn setas_sobem_e_descem_guardando_a_coluna(cx: &mut TestAppContext) {
    let (area, _, cx) = com_area(cx);
    cx.simulate_input("abcd");
    teclar(cx, "enter");
    cx.simulate_input("x");
    teclar(cx, "enter");
    cx.simulate_input("efgh");
    cx.run_until_parked();
    teclar(cx, "left up up");
    cx.simulate_input("1");
    assert_eq!(texto(&area, cx), "abc1d\nx\nefgh");
    teclar(cx, "up");
    cx.simulate_input("2");
    assert_eq!(texto(&area, cx), "2abc1d\nx\nefgh");
}

#[gpui::test]
fn cmd_seta_vai_as_pontas_da_linha_e_do_texto(cx: &mut TestAppContext) {
    let (area, _, cx) = com_area(cx);
    cx.simulate_input("um");
    teclar(cx, "enter");
    cx.simulate_input("dois");
    cx.run_until_parked();
    teclar(cx, "cmd-left");
    cx.simulate_input("[");
    teclar(cx, "cmd-right");
    cx.simulate_input("]");
    teclar(cx, "cmd-up");
    cx.simulate_input("<");
    teclar(cx, "cmd-down");
    cx.simulate_input(">");
    assert_eq!(texto(&area, cx), "<um\n[dois]>");
}

#[gpui::test]
fn copiar_colar_e_desfazer_guardam_as_quebras(cx: &mut TestAppContext) {
    let (area, _, cx) = com_area(cx);
    cx.simulate_input("a");
    teclar(cx, "enter");
    cx.simulate_input("b");
    cx.run_until_parked();
    cx.dispatch_action(acoes::EscolherTudo);
    cx.dispatch_action(acoes::Copiar);
    teclar(cx, "cmd-down enter");
    cx.dispatch_action(acoes::Colar);
    assert_eq!(texto(&area, cx), "a\nb\na\nb");
    cx.dispatch_action(acoes::Desfazer);
    assert_eq!(texto(&area, cx), "a\nb\n");
    let no = arvore(cx).no("MultilineTextInput", "Notas");
    assert_eq!(no.valor(), "a\nb\n");
}

#[gpui::test]
fn apagar_ate_o_comeco_da_linha_nao_pega_a_de_cima(cx: &mut TestAppContext) {
    let (area, _, cx) = com_area(cx);
    cx.simulate_input("um");
    teclar(cx, "enter");
    cx.simulate_input("dois");
    cx.run_until_parked();
    teclar(cx, "cmd-backspace");
    assert_eq!(texto(&area, cx), "um\n");
}

#[gpui::test]
fn a_area_cresce_com_o_texto_ate_o_limite(cx: &mut TestAppContext) {
    let (_, _, cx) = com_area(cx);
    let altura = |cx: &mut VisualTestContext| f32::from(lugar(cx, "area").size.height);
    assert_eq!(altura(cx), 44.0);
    for _ in 0..2 {
        teclar(cx, "enter");
    }
    cx.run_until_parked();
    assert_eq!(altura(cx), 62.0);
    for _ in 0..9 {
        teclar(cx, "enter");
    }
    cx.run_until_parked();
    assert_eq!(altura(cx), 80.0);
}

#[gpui::test]
fn clique_e_arraste_escolhem_entre_linhas(cx: &mut TestAppContext) {
    let (area, _, cx) = com_area(cx);
    cx.simulate_input("abcd");
    teclar(cx, "enter");
    cx.simulate_input("efgh");
    cx.run_until_parked();
    let canto = lugar(cx, "area").origin;
    let inicio = canto + point(px(8.0), px(10.0));
    let fim = canto + point(px(190.0), px(30.0));
    cx.simulate_mouse_down(inicio, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(fim, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(fim, MouseButton::Left, Modifiers::default());
    cx.simulate_input("z");
    assert_eq!(texto(&area, cx), "z");
}

#[gpui::test]
fn deslizante_segue_a_mao_e_as_setas(cx: &mut TestAppContext) {
    let cx = montar(cx, |_, cx| {
        let valor = cx.new(|_| 180.0_f32);
        Box::new(move |_, cx| {
            let (atual, guardado) = (*valor.read(cx), valor.clone());
            div()
                .debug_selector(|| "colunas".into())
                .w(px(212.0))
                .child(
                    Deslizante::novo("d", "Colunas", atual, 120.0..=320.0)
                        .passo(10.0)
                        .dizer(|valor| format!("{valor:.0} pontos"))
                        .ao_mudar(move |novo, _, cx| guardar(&guardado, novo, cx)),
                )
        })
    });
    let valor = |cx: &mut VisualTestContext| arvore(cx).no("Slider", "Colunas").valor().to_owned();
    assert_eq!(valor(cx), "180 pontos");
    let meio = lugar(cx, "colunas").center();
    cx.simulate_mouse_down(meio, MouseButton::Left, Modifiers::default());
    assert_eq!(valor(cx), "220 pontos");
    cx.simulate_mouse_move(
        meio + point(px(20.0), px(90.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert_eq!(valor(cx), "240 pontos");
    cx.simulate_mouse_up(meio, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(meio, None, Modifiers::default());
    assert_eq!(valor(cx), "240 pontos");
    teclar(cx, "right shift-left end");
    assert_eq!(valor(cx), "320 pontos");
    teclar(cx, "home");
    assert_eq!(valor(cx), "120 pontos");
}

#[gpui::test]
fn medidor_muda_com_clique_seta_e_numero(cx: &mut TestAppContext) {
    let cx = montar(cx, |_, cx| {
        let nota = cx.new(|_| 2_u8);
        Box::new(move |_, cx| {
            let (atual, guardada) = (*nota.read(cx), nota.clone());
            div().debug_selector(|| "nota".into()).child(
                Medidor::novo("m", "Nota", atual)
                    .ao_mudar(move |nova, _, cx| guardar(&guardada, nova, cx)),
            )
        })
    });
    let nota = |cx: &mut VisualTestContext| arvore(cx).no("Slider", "Nota").valor().to_owned();
    assert_eq!(nota(cx), "2 de 5");
    let quarta = lugar(cx, "nota").origin + point(px(3.0 * 14.0 + 6.0), px(3.0));
    cx.simulate_click(quarta, Modifiers::default());
    assert_eq!(nota(cx), "4 de 5");
    teclar(cx, "right right");
    assert_eq!(nota(cx), "5 de 5");
    teclar(cx, "1");
    assert_eq!(nota(cx), "1 de 5");
}

#[gpui::test]
fn medidor_que_so_mostra_nao_para_o_tab(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| Medidor::novo("m", "Semelhança", 3));
    let no = arvore(cx).no("Meter", "Semelhança");
    assert_eq!(no.valor(), "3 de 5");
    assert!(!no.interativo());
}

#[gpui::test]
fn clicar_na_cor_copia_o_codigo(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .w(px(240.0))
            .child(
                div()
                    .debug_selector(|| "amostra".into())
                    .w(px(24.0))
                    .child(AmostraDeCor::nova("a", Color::hex(0x3A5F8A))),
            )
            .child(Paleta::nova(
                "p",
                (0..9).map(|parte| Color::hex(0x101010 * (parte + 1))),
            ))
    });
    clicar(cx, "amostra");
    let copiado = |cx: &mut VisualTestContext| {
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default()
    };
    assert_eq!(copiado(cx), "#3A5F8A");
    teclar(cx, "tab enter");
    assert_eq!(copiado(cx), "#101010");
    let pedacos = arvore(cx)
        .nos()
        .iter()
        .filter(|no| no.nome().starts_with("Copiar #"))
        .count();
    assert_eq!(pedacos, 1 + 6);
}

#[gpui::test]
fn barra_de_rolagem_leva_a_lista_e_diz_a_posicao(cx: &mut TestAppContext) {
    let cx = montar(cx, |_, cx| {
        let posicao = cx.new(|_| 0.0_f64);
        Box::new(move |_, cx| {
            let (atual, guardada) = (*posicao.read(cx), posicao.clone());
            let rolagem = Rolagem {
                posicao: atual,
                visivel: 100.0,
                total: 1000.0,
            };
            div()
                .id("lista")
                .debug_selector(|| "lista".into())
                .relative()
                .size(px(104.0))
                .on_click(|_, _, _| {})
                .child(
                    BarraDeRolagem::nova("b", rolagem)
                        .ao_rolar(move |nova, _, cx| guardar(&guardada, nova, cx)),
                )
        })
    });
    let posicao = |cx: &mut VisualTestContext| {
        arvore(cx)
            .no("ScrollBar", "Rolagem")
            .numero()
            .expect("a barra diz onde está")
    };
    assert_eq!(posicao(cx), 0.0);
    let trilho = lugar(cx, "lista");
    let no_meio = point(trilho.right() - px(4.0), trilho.center().y);
    cx.simulate_mouse_down(no_meio, MouseButton::Left, Modifiers::default());
    let antes = posicao(cx);
    assert!((antes - 450.0).abs() < 1.0, "{antes}");
    let embaixo = point(no_meio.x, trilho.bottom() + px(50.0));
    cx.simulate_mouse_move(embaixo, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(embaixo, MouseButton::Left, Modifiers::default());
    assert_eq!(posicao(cx), 900.0);
}
