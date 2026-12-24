use std::time::Duration;

use gpui::{
    AppContext, ClipboardItem, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_ui::{Busca, Campo, CampoNumerico, EventoDoCampo, ModoDeBusca, Procurou, TrocouNumero};

use crate::support::{Diario, arvore, clicar_vezes, lugar, montar, teclar};

const LARGURA_DA_LETRA: f32 = 13.0 * 0.6;

fn com_campo<'a>(
    cx: &'a mut TestAppContext,
    texto: &'static str,
) -> (Entity<Campo>, Diario, &'a mut VisualTestContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let campo = cx.new(|cx| Campo::novo("Nome", cx).com_texto(texto, cx));
        cx.subscribe(&campo, move |_, evento, _| {
            if *evento == EventoDoCampo::Confirmou {
                diario.anotar("confirmou");
            }
        })
        .detach();
        campo.focus_handle(cx).focus(janela, cx);
        guardado = Some(campo.clone());
        Box::new(move |_, _| {
            div()
                .w(px(200.0))
                .debug_selector(|| "campo".into())
                .child(campo.clone())
        })
    });
    let campo = guardado.expect("o campo foi montado");
    (campo, fatos, cx)
}

fn texto(campo: &Entity<Campo>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| campo.read(cx).texto(cx).to_owned())
}

#[gpui::test]
fn escreve_apaga_e_anda_por_letra_e_palavra(cx: &mut TestAppContext) {
    let (campo, _, cx) = com_campo(cx, "");
    cx.simulate_input("fotos de aves");
    teclar(cx, "alt-backspace");
    assert_eq!(texto(&campo, cx), "fotos de ");
    teclar(cx, "cmd-left alt-right");
    cx.simulate_input("!");
    assert_eq!(texto(&campo, cx), "fotos! de ");
    teclar(cx, "delete backspace");
    assert_eq!(texto(&campo, cx), "fotosde ");
}

#[gpui::test]
fn copia_recorta_cola_e_junta_as_linhas(cx: &mut TestAppContext) {
    let (campo, _, cx) = com_campo(cx, "gralha");
    teclar(cx, "cmd-a cmd-c right cmd-v");
    assert_eq!(texto(&campo, cx), "gralhagralha");
    teclar(cx, "alt-shift-left cmd-x");
    assert_eq!(texto(&campo, cx), "");
    cx.write_to_clipboard(ClipboardItem::new_string("uma\nduas".into()));
    teclar(cx, "cmd-v");
    assert_eq!(texto(&campo, cx), "uma duas");
}

#[gpui::test]
fn desfaz_por_palavra_e_refaz(cx: &mut TestAppContext) {
    let (campo, _, cx) = com_campo(cx, "");
    cx.simulate_input("azul claro");
    teclar(cx, "cmd-z");
    let depois_de_um = texto(&campo, cx);
    assert!("azul claro".starts_with(&depois_de_um) && depois_de_um.len() < 10);
    teclar(cx, "cmd-z cmd-z");
    assert_eq!(texto(&campo, cx), "");
    teclar(cx, "cmd-shift-z cmd-shift-z cmd-shift-z");
    assert_eq!(texto(&campo, cx), "azul claro");
}

#[gpui::test]
fn mouse_escolhe_arrastando_e_dois_cliques_pegam_a_palavra(cx: &mut TestAppContext) {
    let (campo, _, cx) = com_campo(cx, "azul claro");
    let area = lugar(cx, "campo");
    let na_letra = |letra: f32| {
        let x = area.left() + px(8.0 + LARGURA_DA_LETRA * letra);
        point(x, area.center().y)
    };
    cx.simulate_mouse_down(na_letra(0.1), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(na_letra(4.0), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(na_letra(4.0), MouseButton::Left, Modifiers::default());
    cx.simulate_input("verde");
    assert_eq!(texto(&campo, cx), "verde claro");
    clicar_vezes(cx, "campo", 3);
    cx.simulate_input("x");
    assert_eq!(texto(&campo, cx), "x");
}

#[gpui::test]
fn enter_confirma_e_a_arvore_mostra_texto_e_erro(cx: &mut TestAppContext) {
    let (campo, fatos, cx) = com_campo(cx, "capa");
    teclar(cx, "enter");
    assert_eq!(fatos.fatos(), ["confirmou"]);
    cx.update(|_, cx| {
        campo.update(cx, |campo, cx| {
            campo.mostrar_erro(Some("Já existe uma pasta com esse nome".into()), cx);
        });
    });
    let no = arvore(cx).no("TextInput", "Nome");
    assert_eq!(no.valor(), "capa");
    assert_eq!(no.descricao(), "Já existe uma pasta com esse nome");
    assert!(no.aceita("SetValue"));
}

#[gpui::test]
fn campo_desativado_sai_do_tab_e_nao_aceita_texto(cx: &mut TestAppContext) {
    let (campo, _, cx) = com_campo(cx, "fixo");
    cx.update(|_, cx| {
        campo.update(cx, |campo, cx| campo.desativar("Pasta do sistema", cx));
    });
    cx.simulate_input("abc");
    teclar(cx, "backspace");
    assert_eq!(texto(&campo, cx), "fixo");
    assert!(!arvore(cx).no("TextInput", "Nome").interativo());
}

fn com_busca(cx: &mut TestAppContext) -> (Entity<Busca>, Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardada = None;
    let cx = montar(cx, |janela, cx| {
        let busca = cx.new(|cx| Busca::nova("Buscar na biblioteca", cx));
        cx.subscribe(&busca, move |_, Procurou { texto, modo }, _| {
            diario.anotar(format!("{modo:?} {texto}"));
        })
        .detach();
        busca.update(cx, |busca, cx| busca.chamar(janela, cx));
        guardada = Some(busca.clone());
        Box::new(move |_, _| busca.clone())
    });
    (guardada.expect("a busca foi montada"), fatos, cx)
}

#[gpui::test]
fn busca_de_texto_responde_a_cada_letra_e_esc_limpa(cx: &mut TestAppContext) {
    let (_, fatos, cx) = com_busca(cx);
    cx.simulate_input("av");
    teclar(cx, "escape");
    assert_eq!(fatos.fatos(), ["Texto a", "Texto av", "Texto "]);
}

#[gpui::test]
fn busca_inteligente_espera_a_pessoa_parar(cx: &mut TestAppContext) {
    let (busca, fatos, cx) = com_busca(cx);
    cx.update(|janela, cx| busca.update(cx, |busca, cx| busca.chamar(janela, cx)));
    cx.update(|_, cx| assert_eq!(busca.read(cx).modo(), ModoDeBusca::Inteligente));
    cx.simulate_input("praia");
    cx.executor().advance_clock(Duration::from_millis(299));
    cx.run_until_parked();
    assert!(fatos.fatos().is_empty());
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(fatos.fatos(), ["Inteligente praia"]);
    assert_eq!(
        arvore(cx).no("Button", "Busca inteligente").ligado(),
        Some("True")
    );
}

#[gpui::test]
fn numero_sobe_com_a_seta_e_respeita_os_limites(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = montar(cx, |janela, cx| {
        let numero = cx.new(|cx| CampoNumerico::novo("Colunas", 4, 1..=20, janela, cx));
        cx.subscribe(&numero, move |_, TrocouNumero(numero), _| {
            diario.anotar(numero.to_string());
        })
        .detach();
        numero.focus_handle(cx).focus(janela, cx);
        Box::new(move |_, _| div().w(px(80.0)).child(numero.clone()))
    });
    teclar(cx, "up shift-up shift-up down");
    assert_eq!(fatos.fatos(), ["5", "15", "20", "19"]);
    teclar(cx, "cmd-a");
    cx.simulate_input("abc");
    teclar(cx, "enter");
    assert_eq!(arvore(cx).no("NumberInput", "Colunas").valor(), "19");
}
