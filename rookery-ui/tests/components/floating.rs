use std::time::Duration;

use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, Modifiers, ParentElement, Styled,
    TestAppContext, VisualTestContext, div, point, px,
};
use rookery_ui::{
    Aviso, Avisos, Botao, Campo, ComMenu, Dialogo, Entrada, Escolheu, ItemDeMenu, Menu, Natureza,
    Resposta, Seletor,
};

use crate::support::{
    Diario, arvore, arvore_do_ultimo_quadro, clicar, montar, montar_sem_leitor, quadros_pedidos,
    teclar,
};

fn entradas(diario: &Diario) -> Vec<Entrada> {
    vec![
        ItemDeMenu::novo("Abrir")
            .atalho("↩")
            .ao_escolher(diario.ao_agir("abriu"))
            .into(),
        ItemDeMenu::novo("Exportar")
            .desativado("Escolha um item")
            .ao_escolher(diario.ao_agir("exportou"))
            .into(),
        ItemDeMenu::novo("Mover para")
            .submenu([
                ItemDeMenu::novo("Entrada")
                    .ao_escolher(diario.ao_agir("moveu para a entrada"))
                    .into(),
                ItemDeMenu::novo("Arquivo")
                    .ao_escolher(diario.ao_agir("moveu para o arquivo"))
                    .into(),
            ])
            .into(),
        Entrada::Divisor,
        ItemDeMenu::novo("Apagar")
            .natureza(Natureza::Apagar)
            .ao_escolher(diario.ao_agir("apagou"))
            .into(),
    ]
}

fn com_menu(cx: &mut TestAppContext) -> (Entity<Menu>, Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let mut guardado = None;
    let itens = entradas(&diario);
    let cx = montar(cx, |_, cx| {
        let menu = cx.new(|cx| Menu::novo("Ações", itens, cx));
        guardado = Some(menu.clone());
        Box::new(move |_, _| {
            let gatilho = div()
                .debug_selector(|| "gatilho".into())
                .child(Botao::novo("g", "Ações do item").ao_clicar(Menu::alternador(&menu)));
            ComMenu::novo(gatilho, &menu)
        })
    });
    (guardado.expect("o menu foi montado"), diario, cx)
}

fn aberto(menu: &Entity<Menu>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| menu.read(cx).aberto())
}

#[gpui::test]
fn menu_abre_no_primeiro_item_pelo_teclado_e_devolve_o_foco(cx: &mut TestAppContext) {
    let (menu, _, cx) = com_menu(cx);
    teclar(cx, "tab enter");
    assert_eq!(arvore(cx).nome_em_foco(), "Abrir");
    teclar(cx, "escape");
    assert!(!aberto(&menu, cx));
    assert_eq!(arvore(cx).nome_em_foco(), "Ações do item");
}

#[gpui::test]
fn setas_pulam_o_desativado_e_o_divisor_e_enter_escolhe(cx: &mut TestAppContext) {
    let (menu, diario, cx) = com_menu(cx);
    teclar(cx, "tab enter down");
    assert_eq!(arvore(cx).nome_em_foco(), "Mover para");
    teclar(cx, "down");
    assert_eq!(arvore(cx).nome_em_foco(), "Apagar");
    teclar(cx, "down");
    assert_eq!(arvore(cx).nome_em_foco(), "Abrir");
    teclar(cx, "up enter");
    assert_eq!(diario.fatos(), ["apagou"]);
    assert!(!aberto(&menu, cx));
}

#[gpui::test]
fn letra_leva_ao_item_e_a_ponta_responde_a_home_e_end(cx: &mut TestAppContext) {
    let (_, _, cx) = com_menu(cx);
    teclar(cx, "tab enter m");
    assert_eq!(arvore(cx).nome_em_foco(), "Mover para");
    teclar(cx, "end");
    assert_eq!(arvore(cx).nome_em_foco(), "Apagar");
    teclar(cx, "home");
    assert_eq!(arvore(cx).nome_em_foco(), "Abrir");
}

#[gpui::test]
fn submenu_abre_para_a_direita_e_esc_fecha_um_de_cada_vez(cx: &mut TestAppContext) {
    let (menu, diario, cx) = com_menu(cx);
    teclar(cx, "tab enter down right");
    assert_eq!(arvore(cx).nome_em_foco(), "Entrada");
    assert_eq!(
        arvore(cx).no("MenuItem", "Mover para").expandido(),
        Some(true)
    );
    teclar(cx, "escape");
    assert!(aberto(&menu, cx));
    assert_eq!(arvore(cx).nome_em_foco(), "Mover para");
    teclar(cx, "right down enter");
    assert_eq!(diario.fatos(), ["moveu para o arquivo"]);
    assert!(!aberto(&menu, cx));
}

#[gpui::test]
fn clique_fora_fecha_o_menu_sem_acionar_o_que_esta_embaixo(cx: &mut TestAppContext) {
    let (menu, diario, cx) = com_menu(cx);
    clicar(cx, "gatilho");
    assert!(aberto(&menu, cx));
    clicar(cx, "gatilho");
    assert!(!aberto(&menu, cx));
    assert!(diario.fatos().is_empty());
}

#[gpui::test]
fn menu_de_contexto_abre_no_ponto_e_o_clique_escolhe(cx: &mut TestAppContext) {
    let (menu, diario, cx) = com_menu(cx);
    let ponto = point(px(200.0), px(200.0));
    cx.update(|janela, cx| {
        menu.update(cx, |menu, cx| menu.abrir_em(ponto, janela, cx));
    });
    cx.run_until_parked();
    cx.simulate_click(ponto + point(px(20.0), px(15.0)), Modifiers::default());
    assert_eq!(diario.fatos(), ["abriu"]);
}

#[gpui::test]
fn item_desativado_do_menu_nao_age_com_clique(cx: &mut TestAppContext) {
    let (menu, diario, cx) = com_menu(cx);
    let ponto = point(px(200.0), px(200.0));
    cx.update(|janela, cx| {
        menu.update(cx, |menu, cx| menu.abrir_em(ponto, janela, cx));
    });
    cx.run_until_parked();
    cx.simulate_click(ponto + point(px(20.0), px(45.0)), Modifiers::default());
    assert!(aberto(&menu, cx));
    assert!(diario.fatos().is_empty());
}

#[gpui::test]
fn seletor_abre_na_escolhida_e_confirma_com_enter(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = montar(cx, |_, cx| {
        let seletor = cx.new(|cx| Seletor::novo("Ordem", ["Nome", "Data", "Tamanho"], cx));
        seletor.update(cx, |seletor, cx| seletor.escolher(Some(1), cx));
        cx.subscribe(&seletor, move |_, Escolheu(indice), _| {
            diario.anotar(indice.to_string());
        })
        .detach();
        Box::new(move |_, _| div().w(px(200.0)).child(seletor.clone()))
    });
    assert_eq!(arvore(cx).no("ComboBox", "Ordem").valor(), "Data");
    teclar(cx, "tab down");
    assert_eq!(arvore(cx).nome_em_foco(), "Data");
    teclar(cx, "down enter");
    assert_eq!(fatos.fatos(), ["2"]);
    let depois = arvore(cx);
    assert_eq!(depois.nome_em_foco(), "Ordem");
    assert_eq!(depois.no("ComboBox", "Ordem").valor(), "Tamanho");
    teclar(cx, "enter up escape");
    assert_eq!(fatos.fatos(), ["2"]);
}

fn com_dialogo(
    cx: &mut TestAppContext,
    natureza: Natureza,
) -> (Entity<Dialogo>, Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardado = None;
    let cx = montar(cx, |_, cx| {
        let campo = cx.new(|cx| Campo::novo("Nome da pasta", cx));
        let primeiro = campo.focus_handle(cx);
        let dialogo = cx.new(|cx| {
            Dialogo::novo("Criar a pasta?", "Ela fica na biblioteca.", "Criar", cx)
                .natureza(natureza)
                .conteudo(campo, Some(primeiro))
        });
        cx.subscribe(&dialogo, move |_, resposta: &Resposta, _| {
            diario.anotar(format!("{resposta:?}"));
        })
        .detach();
        guardado = Some(dialogo.clone());
        Box::new(move |_, _| {
            let abrir = dialogo.clone();
            div()
                .child(
                    Botao::novo("nova", "Nova pasta").ao_clicar(move |_, janela, cx| {
                        abrir.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
                    }),
                )
                .child(Botao::novo("outro", "Outro"))
                .child(dialogo.clone())
        })
    });
    (guardado.expect("o diálogo foi montado"), fatos, cx)
}

#[gpui::test]
fn dialogo_prende_o_foco_nos_dois_sentidos(cx: &mut TestAppContext) {
    let (_, _, cx) = com_dialogo(cx, Natureza::Comum);
    teclar(cx, "tab enter");
    let mut nomes = vec![arvore(cx).nome_em_foco()];
    for _ in 0..3 {
        teclar(cx, "tab");
        nomes.push(arvore(cx).nome_em_foco());
    }
    assert_eq!(
        nomes,
        ["Nome da pasta", "Cancelar", "Criar", "Nome da pasta"]
    );
    teclar(cx, "shift-tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Criar");
}

#[gpui::test]
fn enter_no_campo_confirma_e_o_foco_volta_ao_botao(cx: &mut TestAppContext) {
    let (dialogo, fatos, cx) = com_dialogo(cx, Natureza::Comum);
    teclar(cx, "tab enter");
    cx.simulate_input("Aves");
    teclar(cx, "enter");
    assert_eq!(fatos.fatos(), ["Confirmou"]);
    assert!(!cx.update(|_, cx| dialogo.read(cx).aberto()));
    assert_eq!(arvore(cx).nome_em_foco(), "Nova pasta");
}

#[gpui::test]
fn esc_cancela_e_enter_no_cancelar_nao_confirma(cx: &mut TestAppContext) {
    let (_, fatos, cx) = com_dialogo(cx, Natureza::Comum);
    teclar(cx, "tab enter escape");
    teclar(cx, "enter tab enter");
    assert_eq!(fatos.fatos(), ["Cancelou", "Cancelou"]);
}

#[gpui::test]
fn dialogo_que_apaga_comeca_no_cancelar_e_enter_no_campo_nao_apaga(cx: &mut TestAppContext) {
    let (dialogo, fatos, cx) = com_dialogo(cx, Natureza::Apagar);
    teclar(cx, "tab enter");
    assert_eq!(arvore(cx).nome_em_foco(), "Cancelar");
    teclar(cx, "shift-tab enter");
    assert!(fatos.fatos().is_empty());
    assert!(cx.update(|_, cx| dialogo.read(cx).aberto()));
}

fn com_avisos(cx: &mut TestAppContext) -> (Entity<Avisos>, &mut VisualTestContext) {
    let (avisos, cx) = com_avisos_sem_leitor(cx);
    cx.simulate_accessibility_activation();
    (avisos, cx)
}

fn com_avisos_sem_leitor(cx: &mut TestAppContext) -> (Entity<Avisos>, &mut VisualTestContext) {
    let mut guardados = None;
    let cx = montar_sem_leitor(cx, |_, cx| {
        let avisos = cx.new(Avisos::novos);
        guardados = Some(avisos.clone());
        Box::new(move |_, _| div().size_full().child(avisos.clone()))
    });
    (guardados.expect("os avisos foram montados"), cx)
}

fn mostrar(avisos: &Entity<Avisos>, aviso: Aviso, cx: &mut VisualTestContext) {
    cx.update(|janela, cx| {
        avisos.update(cx, |avisos, cx| avisos.mostrar(aviso, janela, cx));
    });
}

fn passar(segundos: u64, cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_secs(segundos));
    cx.run_until_parked();
}

#[gpui::test]
fn aviso_com_desfazer_fica_dez_segundos(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos(cx);
    let diario = Diario::default();
    let aviso = Aviso::novo("3 itens na lixeira").oferecer("Desfazer", diario.ao_agir("desfez"));
    mostrar(&avisos, aviso.clone(), cx);
    passar(9, cx);
    arvore(cx).no("Status", "3 itens na lixeira");
    passar(1, cx);
    assert!(!cx.update(|_, cx| avisos.read(cx).aberto()));
    mostrar(&avisos, aviso, cx);
    teclar(cx, "tab enter");
    assert_eq!(diario.fatos(), ["desfez"]);
    assert!(!cx.update(|_, cx| avisos.read(cx).aberto()));
}

#[gpui::test]
fn aviso_nao_some_com_o_mouse_em_cima_nem_com_o_foco_dentro(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos(cx);
    let diario = Diario::default();
    mostrar(
        &avisos,
        Aviso::novo("Item apagado").oferecer("Desfazer", diario.ao_agir("desfez")),
        cx,
    );
    teclar(cx, "tab");
    passar(60, cx);
    assert!(cx.update(|_, cx| avisos.read(cx).aberto()));
    let tela = cx.update(|janela, _| janela.viewport_size());
    let em_cima = point(tela.width / 2.0, tela.height - px(70.0));
    cx.update(|janela, cx| janela.blur(cx));
    cx.simulate_mouse_move(em_cima, None, Modifiers::default());
    passar(60, cx);
    assert!(cx.update(|_, cx| avisos.read(cx).aberto()));
    cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::default());
    passar(10, cx);
    assert!(!cx.update(|_, cx| avisos.read(cx).aberto()));
}

#[gpui::test]
fn andamento_fica_ate_o_app_trocar_e_erro_usa_papel_de_alerta(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos(cx);
    mostrar(&avisos, Aviso::andamento("Importando", 0.5), cx);
    passar(600, cx);
    arvore(cx).no("ProgressIndicator", "Importando");
    mostrar(&avisos, Aviso::erro("O disco está cheio"), cx);
    arvore(cx).no("Alert", "O disco está cheio");
}

fn dito_ao_mostrar(
    avisos: &Entity<Avisos>,
    aviso: Aviso,
    papel: &str,
    frase: &str,
    cx: &mut VisualTestContext,
) -> String {
    mostrar(avisos, aviso, cx);
    let dito = arvore_do_ultimo_quadro(cx)
        .no(papel, frase)
        .valor()
        .to_owned();
    quadros_pedidos(cx);
    assert_eq!(quadros_pedidos(cx), 0, "o aviso parado pede quadros");
    let depois = arvore_do_ultimo_quadro(cx).no(papel, frase);
    assert_eq!(depois.valor(), "", "a frase ficou para ser lida outra vez");
    dito
}

#[gpui::test]
fn o_leitor_de_tela_diz_cada_aviso_uma_vez(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos(cx);
    for _ in 0..2 {
        let aviso = Aviso::novo("Item apagado").oferecer("Desfazer", |_, _| {});
        let dito = dito_ao_mostrar(&avisos, aviso, "Status", "Item apagado", cx);
        assert_eq!(dito, "Item apagado. Desfazer");
    }
    let erro = Aviso::erro("O disco está cheio.");
    let dito = dito_ao_mostrar(&avisos, erro, "Alert", "O disco está cheio.", cx);
    assert_eq!(dito, "O disco está cheio.");
}

#[gpui::test]
fn o_leitor_de_tela_diz_so_o_comeco_e_o_fim_do_andamento(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos(cx);
    let passo = |frase: &'static str, fracao| Aviso::andamento(frase, fracao);
    let mut ditos = Vec::new();
    for (frase, aviso) in [
        ("Guardando 1 de 3", passo("Guardando 1 de 3", 0.3)),
        ("Guardando 2 de 3", passo("Guardando 2 de 3", 0.6)),
        ("3 guardados", Aviso::novo("3 guardados")),
        ("Guardando 1 de 2", passo("Guardando 1 de 2", 0.5)),
    ] {
        ditos.push(dito_ao_mostrar(&avisos, aviso, "Status", frase, cx));
    }
    assert_eq!(
        ditos,
        ["Guardando 1 de 3", "", "3 guardados", "Guardando 1 de 2"]
    );
}

#[gpui::test]
fn andamento_que_anda_antes_do_primeiro_quadro_ainda_e_dito(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos(cx);
    cx.update(|janela, cx| {
        avisos.update(cx, |avisos, cx| {
            avisos.mostrar(Aviso::andamento("Guardando 1 de 3", 0.3), janela, cx);
            avisos.mostrar(Aviso::andamento("Guardando 2 de 3", 0.6), janela, cx);
        });
    });
    let arvore = arvore_do_ultimo_quadro(cx);
    assert_eq!(
        arvore.no("Status", "Guardando 2 de 3").valor(),
        "Guardando 2 de 3"
    );
}

#[gpui::test]
fn sem_leitor_de_tela_o_aviso_nao_pede_quadro_a_mais(cx: &mut TestAppContext) {
    let (avisos, cx) = com_avisos_sem_leitor(cx);
    mostrar(&avisos, Aviso::novo("Item apagado"), cx);
    assert_eq!(quadros_pedidos(cx), 0);
}
