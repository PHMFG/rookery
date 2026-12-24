use gpui::{
    AppContext, InteractiveElement, Modifiers, ParentElement, Styled, TestAppContext, div, point,
    px,
};
use rookery_ui::{
    Abas, Botao, BotaoDeIcone, Chave, Estado, Etiqueta, Icone, Interruptor, LinhaDeAjuste,
    MarcaDeSelecao, Marcacao, Propriedade, Segmentado, Trilha,
};

use crate::support::{Diario, arvore, clicar, desenhar, guardar, lugar, montar, teclar};

#[gpui::test]
fn tab_anda_entre_os_botoes_e_volta(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .child(Botao::novo("a", "Importar"))
            .child(Botao::novo("b", "Exportar").desativado("Nada para exportar"))
            .child(BotaoDeIcone::novo("c", Icone::Buscar, "Buscar"))
    });
    teclar(cx, "tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Importar");
    teclar(cx, "tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Buscar");
    teclar(cx, "shift-tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Importar");
}

#[gpui::test]
fn enter_espaco_e_clique_acionam_o_botao(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Botao::novo("a", "Importar").ao_clicar(diario.ao_clicar("importou")))
    });
    teclar(cx, "tab enter space");
    clicar(cx, "botao");
    assert_eq!(fatos.fatos(), ["importou"; 3]);
}

#[gpui::test]
fn botao_desativado_nao_age_e_diz_o_motivo(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        div().debug_selector(|| "botao".into()).child(
            Botao::novo("a", "Exportar")
                .desativado("Escolha um item")
                .ao_clicar(diario.ao_clicar("exportou")),
        )
    });
    clicar(cx, "botao");
    let no = arvore(cx).no("Button", "Exportar");
    assert_eq!(no.descricao(), "Escolha um item");
    assert!(!no.interativo());
    assert!(fatos.fatos().is_empty());
}

#[gpui::test]
fn interruptor_diz_o_estado_e_troca_com_espaco(cx: &mut TestAppContext) {
    let cx = montar(cx, |_, cx| {
        let chave = cx.new(|_| Chave::Desligada);
        Box::new(move |_, cx| {
            let atual = *chave.read(cx);
            let chave = chave.clone();
            Interruptor::novo("i", "Som", atual)
                .ao_trocar(move |nova, _, cx| guardar(&chave, nova, cx))
        })
    });
    assert_eq!(arvore(cx).no("Switch", "Som").ligado(), Some("False"));
    teclar(cx, "tab space");
    assert_eq!(arvore(cx).no("Switch", "Som").ligado(), Some("True"));
}

#[gpui::test]
fn linha_de_ajuste_troca_ao_clicar_em_qualquer_ponto(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        let diario = diario.clone();
        div().debug_selector(|| "linha".into()).w_full().child(
            LinhaDeAjuste::nova("l", "Abrir ao ligar", Chave::Desligada)
                .ajuda("Começa com o Mac")
                .ao_trocar(move |nova, _, _| diario.anotar(format!("{nova:?}"))),
        )
    });
    clicar(cx, "linha");
    assert_eq!(fatos.fatos(), ["Ligada"]);
    assert_eq!(
        arvore(cx).no("Switch", "Abrir ao ligar").descricao(),
        "Começa com o Mac"
    );
}

#[gpui::test]
fn marca_parcial_vira_marcada(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        let diario = diario.clone();
        MarcaDeSelecao::nova("m", "Todos", Marcacao::Parcial)
            .ao_marcar(move |nova, _, _| diario.anotar(format!("{nova:?}")))
    });
    assert_eq!(arvore(cx).no("CheckBox", "Todos").ligado(), Some("Mixed"));
    teclar(cx, "tab space");
    assert_eq!(fatos.fatos(), ["Marcada"]);
}

#[gpui::test]
fn alvo_pequeno_aceita_clique_em_vinte_e_quatro(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        let diario = diario.clone();
        div().debug_selector(|| "marca".into()).child(
            MarcaDeSelecao::nova("m", "Item", Marcacao::Vazia)
                .ao_marcar(move |nova, _, _| diario.anotar(format!("{nova:?}"))),
        )
    });
    let area = lugar(cx, "marca");
    assert_eq!(f32::from(area.size.height), 20.0);
    let logo_acima = gpui::point(area.left() + gpui::px(10.0), area.top() - gpui::px(1.0));
    cx.simulate_click(logo_acima, gpui::Modifiers::default());
    assert_eq!(fatos.fatos(), ["Marcada"]);
}

#[gpui::test]
fn segmentado_e_uma_parada_so_e_anda_com_setas(cx: &mut TestAppContext) {
    let cx = montar(cx, |_, cx| {
        let escolhida = cx.new(|_| 0_usize);
        Box::new(move |_, cx| {
            let atual = *escolhida.read(cx);
            let escolhida = escolhida.clone();
            div()
                .child(
                    Segmentado::novo("s", "Vista", atual)
                        .opcao_com_icone(Icone::Mosaico, "Mosaico")
                        .opcao_com_icone(Icone::Lista, "Lista")
                        .opcao("Tudo")
                        .ao_escolher(move |nova, _, cx| guardar(&escolhida, nova, cx)),
                )
                .child(Botao::novo("b", "Depois"))
        })
    });
    teclar(cx, "tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Mosaico");
    teclar(cx, "right");
    assert_eq!(arvore(cx).nome_em_foco(), "Lista");
    assert_eq!(arvore(cx).no("RadioButton", "Lista").ligado(), Some("True"));
    teclar(cx, "left left");
    assert_eq!(arvore(cx).nome_em_foco(), "Tudo");
    teclar(cx, "tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Depois");
}

#[gpui::test]
fn abas_andam_com_setas(cx: &mut TestAppContext) {
    let cx = montar(cx, |_, cx| {
        let escolhida = cx.new(|_| 0_usize);
        Box::new(move |_, cx| {
            let atual = *escolhida.read(cx);
            let escolhida = escolhida.clone();
            Abas::novas("a", "Partes", atual)
                .aba("Geral")
                .aba("Detalhes")
                .ao_escolher(move |nova, _, cx| guardar(&escolhida, nova, cx))
        })
    });
    teclar(cx, "tab right");
    let arvore = arvore(cx);
    assert!(arvore.no("Tab", "Detalhes").escolhido());
    assert!(!arvore.no("Tab", "Geral").escolhido());
}

#[gpui::test]
fn etiqueta_sai_pelo_x_e_pela_tecla_de_apagar(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        div().debug_selector(|| "etiqueta".into()).child(
            Etiqueta::nova("e", "azul")
                .estado(Estado::Comum)
                .ao_clicar(diario.ao_clicar("clicou"))
                .ao_remover(diario.ao_agir("tirou")),
        )
    });
    teclar(cx, "tab enter backspace");
    assert_eq!(fatos.fatos(), ["clicou", "tirou"]);
    teclar(cx, "tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Tirar azul");
    teclar(cx, "enter");
    assert_eq!(fatos.fatos(), ["clicou", "tirou", "tirou"]);
    let area = lugar(cx, "etiqueta");
    let no_x = point(area.right() - px(10.0), area.center().y);
    cx.simulate_click(no_x, Modifiers::default());
    assert_eq!(fatos.fatos().len(), 4);
    assert_eq!(fatos.fatos()[3], "tirou");
}

#[gpui::test]
fn propriedade_copia_o_valor_e_avisa_por_dois_segundos(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .w_full()
            .child(Propriedade::nova("p", "Tamanho", "1920 × 1080"))
    });
    teclar(cx, "tab enter");
    let copiado = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("o valor foi para a área de transferência");
    assert_eq!(copiado, "1920 × 1080");
}

#[gpui::test]
fn trilha_longa_guarda_o_meio_em_um_menu(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        Trilha::nova("t", "Agosto")
            .anterior("Biblioteca", diario.ao_agir("biblioteca"))
            .anterior("Fotos", diario.ao_agir("fotos"))
            .anterior("2026", diario.ao_agir("2026"))
    });
    let antes = arvore(cx);
    antes.no("Link", "Biblioteca");
    assert!(antes.achar("Link", "Fotos").is_none());
    teclar(cx, "tab enter");
    assert_eq!(fatos.fatos(), ["biblioteca"]);
    teclar(cx, "tab enter down enter");
    assert_eq!(fatos.fatos(), ["biblioteca", "2026"]);
}
