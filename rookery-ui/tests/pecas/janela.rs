use std::path::PathBuf;

use gpui::{
    AppContext, Entity, ExternalPaths, FileDropEvent, InteractiveElement, Modifiers, ParentElement,
    Styled, TestAppContext, VisualTestContext, div, px, size,
};
use rookery_ui::{
    AreaDeSoltar, Botao, BotaoDeIcone, CartaoDeItem, Icone, ItemDeNavegacao, Moldura, Placa,
    PorCima, Propriedade,
};

use crate::apoio::{
    Diario, arvore, clicar, clicar_vezes, desenhar, guardar, lugar, montar, teclar,
};

const ALTURA: f32 = 600.0;
const LARGURA_ESTREITA: f32 = 700.0;

fn com_moldura(cx: &mut TestAppContext) -> (Entity<PorCima>, &mut VisualTestContext) {
    let por_cima = cx.new(|_| PorCima::Nada);
    let guardada = por_cima.clone();
    let cx = montar(cx, move |_, _| {
        Box::new(move |_, cx| {
            let (abrir, recolher) = (guardada.clone(), guardada.clone());
            let botao = Botao::novo("abrir", "Barra").ao_clicar(move |_, _, cx| {
                let nova = match abrir.read(cx) {
                    PorCima::Barra => PorCima::Nada,
                    PorCima::Nada | PorCima::Inspetor => PorCima::Barra,
                };
                guardar(&abrir, nova, cx);
            });
            let moldura = Moldura::nova(Placa::nova("galeria"), div())
                .na_barra(ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo"))
                .ferramenta(div().debug_selector(|| "abrir".into()).child(botao))
                .inspetor(Propriedade::nova("formato", "Formato", "PNG"))
                .por_cima(*guardada.read(cx))
                .ao_recolher(move |_, cx| guardar(&recolher, PorCima::Nada, cx));
            div().absolute().inset_0().child(moldura)
        })
    });
    (por_cima, cx)
}

fn alargar(largura: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(largura), px(ALTURA)));
    cx.run_until_parked();
}

fn regioes(cx: &mut VisualTestContext) -> [bool; 2] {
    let arvore = arvore(cx);
    [
        ("Navigation", "Barra lateral"),
        ("Complementary", "Inspetor"),
    ]
    .map(|(papel, nome)| arvore.achar(papel, nome).is_some())
}

#[gpui::test]
fn moldura_recolhe_o_inspetor_e_depois_a_barra(cx: &mut TestAppContext) {
    let (_, cx) = com_moldura(cx);
    for (largura, esperadas) in [
        (1200.0, [true, true]),
        (900.0, [true, false]),
        (LARGURA_ESTREITA, [false, false]),
        (400.0, [false, false]),
    ] {
        alargar(largura, cx);
        assert_eq!(regioes(cx), esperadas, "com {largura} de largura");
        arvore(cx).no("Main", "Conteúdo");
        arvore(cx).no("Toolbar", "Ferramentas");
    }
}

#[gpui::test]
fn barra_por_cima_fecha_com_esc_e_com_clique_fora(cx: &mut TestAppContext) {
    let (por_cima, cx) = com_moldura(cx);
    alargar(LARGURA_ESTREITA, cx);
    let aberta = |cx: &mut VisualTestContext| cx.update(|_, cx| *por_cima.read(cx));
    clicar(cx, "abrir");
    assert_eq!(regioes(cx), [true, false]);
    teclar(cx, "escape");
    assert_eq!(aberta(cx), PorCima::Nada);
    let botao = lugar(cx, "abrir").center();
    cx.simulate_click(botao, Modifiers::default());
    assert_eq!(aberta(cx), PorCima::Barra);
    cx.simulate_click(
        gpui::point(px(LARGURA_ESTREITA - 40.0), px(ALTURA / 2.0)),
        Modifiers::default(),
    );
    assert_eq!(aberta(cx), PorCima::Nada);
}

#[gpui::test]
fn placa_compacta_ocupa_o_topo(cx: &mut TestAppContext) {
    let (_, cx) = com_moldura(cx);
    alargar(400.0, cx);
    arvore(cx).no("Banner", "galeria");
    alargar(1200.0, cx);
    arvore(cx).no("Banner", "galeria");
}

fn com_cartao(cx: &mut TestAppContext) -> (Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        let mais = BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações")
            .ao_clicar(fatos.ao_clicar("mais"));
        let cartao = CartaoDeItem::novo("cartao", "gralha", "PNG", div().h(px(100.0)))
            .acao(div().debug_selector(|| "mais".into()).child(mais))
            .ao_escolher(fatos.ao_clicar("escolheu"))
            .ao_abrir(fatos.ao_agir("abriu"));
        div()
            .w(px(200.0))
            .debug_selector(|| "cartao".into())
            .child(cartao)
    });
    (diario, cx)
}

#[gpui::test]
fn acao_do_cartao_aparece_com_o_mouse_e_nao_escolhe_o_item(cx: &mut TestAppContext) {
    let (diario, cx) = com_cartao(cx);
    let meio = lugar(cx, "cartao").center();
    cx.simulate_mouse_move(meio, None, Modifiers::default());
    clicar(cx, "mais");
    assert_eq!(diario.fatos(), ["mais"]);
}

#[gpui::test]
fn cartao_escolhe_com_um_clique_e_abre_com_dois(cx: &mut TestAppContext) {
    let (diario, cx) = com_cartao(cx);
    clicar_vezes(cx, "cartao", 2);
    assert_eq!(diario.fatos(), ["escolheu", "abriu"]);
}

#[gpui::test]
fn cartao_escolhe_com_espaco_abre_com_enter_e_mostra_as_acoes_no_foco(cx: &mut TestAppContext) {
    let (diario, cx) = com_cartao(cx);
    teclar(cx, "tab space enter");
    assert_eq!(diario.fatos(), ["escolheu", "abriu"]);
    teclar(cx, "tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Mais ações");
    teclar(cx, "enter");
    assert_eq!(diario.fatos(), ["escolheu", "abriu", "mais"]);
}

fn arrastar_arquivo(cx: &mut VisualTestContext, marca: &'static str) {
    let position = lugar(cx, marca).center();
    let paths = ExternalPaths([PathBuf::from("gralha.png")].into_iter().collect());
    cx.simulate_event(FileDropEvent::Entered { position, paths });
    cx.simulate_event(FileDropEvent::Pending { position });
}

fn soltar_arquivo(cx: &mut VisualTestContext, marca: &'static str) {
    arrastar_arquivo(cx, marca);
    let position = lugar(cx, marca).center();
    cx.simulate_event(FileDropEvent::Submit { position });
}

#[gpui::test]
fn area_e_item_da_barra_recebem_arquivos(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = desenhar(cx, move |_, _| {
        let anotar = |onde: &'static str| {
            let fatos = fatos.clone();
            move |arquivos: &[PathBuf], _: &mut _, _: &mut _| {
                fatos.anotar(format!("{onde}: {}", arquivos[0].display()));
            }
        };
        div()
            .w(px(300.0))
            .child(div().debug_selector(|| "pasta".into()).child(
                ItemDeNavegacao::novo("pasta", Icone::Pasta, "Fotos").ao_soltar(anotar("pasta")),
            ))
            .child(
                div()
                    .h(px(200.0))
                    .debug_selector(|| "area".into())
                    .child(AreaDeSoltar::nova("area", "Soltar arquivos").ao_soltar(anotar("área"))),
            )
    });
    soltar_arquivo(cx, "pasta");
    soltar_arquivo(cx, "area");
    assert_eq!(diario.fatos(), ["pasta: gralha.png", "área: gralha.png"]);
}
