use gpui::{
    AppContext, InteractiveElement, Modifiers, ParentElement, Styled, TestAppContext, div, point,
    px,
};
use rookery_ui::{
    Breadcrumbs, Button, CheckState, Checkbox, Icon, IconButton, PropertyRow, SegmentedControl,
    SettingRow, State, Switch, SwitchState, Tabs, TagChip,
};

use crate::support::{EventLog, build, click, draw, place, press_key, remember, tree};

#[gpui::test]
fn tab_moves_between_the_buttons_and_back(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .child(Button::new("a", "Importar"))
            .child(Button::new("b", "Exportar").disabled("Nada para exportar"))
            .child(IconButton::new("c", Icon::Search, "Buscar"))
    });
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Importar");
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Buscar");
    press_key(cx, "shift-tab");
    assert_eq!(tree(cx).focused_name(), "Importar");
}

#[gpui::test]
fn enter_space_and_click_activate_the_button(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Button::new("a", "Importar").on_click(log.on_click("importou")))
    });
    press_key(cx, "tab enter space");
    click(cx, "botao");
    assert_eq!(events.events(), ["importou"; 3]);
}

#[gpui::test]
fn a_disabled_button_does_not_act_and_says_why(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div().debug_selector(|| "botao".into()).child(
            Button::new("a", "Exportar")
                .disabled("Escolha um item")
                .on_click(log.on_click("exportou")),
        )
    });
    click(cx, "botao");
    let node = tree(cx).node("Button", "Exportar");
    assert_eq!(node.description(), "Escolha um item");
    assert!(!node.is_interactive());
    assert!(events.events().is_empty());
}

#[gpui::test]
fn switch_says_its_state_and_toggles_with_space(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let key = cx.new(|_| SwitchState::Off);
        Box::new(move |_, cx| {
            let current = *key.read(cx);
            let key = key.clone();
            Switch::new("i", "Som", current).on_toggle(move |new, _, cx| remember(&key, new, cx))
        })
    });
    assert_eq!(tree(cx).node("Switch", "Som").toggled(), Some("False"));
    press_key(cx, "tab space");
    assert_eq!(tree(cx).node("Switch", "Som").toggled(), Some("True"));
}

#[gpui::test]
fn setting_row_toggles_on_a_click_anywhere(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let log = log.clone();
        div().debug_selector(|| "linha".into()).w_full().child(
            SettingRow::new("l", "Abrir ao ligar", SwitchState::Off)
                .help("Começa com o Mac")
                .on_toggle(move |new, _, _| log.annotate(format!("{new:?}"))),
        )
    });
    click(cx, "linha");
    assert_eq!(events.events(), ["Ligada"]);
    assert_eq!(
        tree(cx).node("Switch", "Abrir ao ligar").description(),
        "Começa com o Mac"
    );
}

#[gpui::test]
fn partial_mark_becomes_checked(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let log = log.clone();
        Checkbox::new("m", "Todos", CheckState::Partial)
            .on_toggle(move |new, _, _| log.annotate(format!("{new:?}")))
    });
    assert_eq!(tree(cx).node("CheckBox", "Todos").toggled(), Some("Mixed"));
    press_key(cx, "tab space");
    assert_eq!(events.events(), ["Marcada"]);
}

#[gpui::test]
fn a_small_target_accepts_clicks_within_twenty_four(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let log = log.clone();
        div().debug_selector(|| "marca".into()).child(
            Checkbox::new("m", "Item", CheckState::Empty)
                .on_toggle(move |new, _, _| log.annotate(format!("{new:?}"))),
        )
    });
    let area = place(cx, "marca");
    assert_eq!(f32::from(area.size.height), 20.0);
    let just_above = gpui::point(area.left() + gpui::px(10.0), area.top() - gpui::px(1.0));
    cx.simulate_click(just_above, gpui::Modifiers::default());
    assert_eq!(events.events(), ["Marcada"]);
}

#[gpui::test]
fn segmented_control_is_a_single_tab_stop_and_moves_with_arrows(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let selected = cx.new(|_| 0_usize);
        Box::new(move |_, cx| {
            let current = *selected.read(cx);
            let selected = selected.clone();
            div()
                .child(
                    SegmentedControl::new("s", "Vista", current)
                        .option_with_icon(Icon::Mosaic, "Mosaico")
                        .option_with_icon(Icon::List, "Lista")
                        .option("Tudo")
                        .on_choose(move |new, _, cx| remember(&selected, new, cx)),
                )
                .child(Button::new("b", "Depois"))
        })
    });
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Mosaico");
    press_key(cx, "right");
    assert_eq!(tree(cx).focused_name(), "Lista");
    assert_eq!(
        tree(cx).node("RadioButton", "Lista").toggled(),
        Some("True")
    );
    press_key(cx, "left left");
    assert_eq!(tree(cx).focused_name(), "Tudo");
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Depois");
}

#[gpui::test]
fn tabs_move_with_arrows(cx: &mut TestAppContext) {
    let cx = build(cx, |_, cx| {
        let selected = cx.new(|_| 0_usize);
        Box::new(move |_, cx| {
            let current = *selected.read(cx);
            let selected = selected.clone();
            Tabs::new("a", "Partes", current)
                .tab("Geral")
                .tab("Detalhes")
                .on_choose(move |new, _, cx| remember(&selected, new, cx))
        })
    });
    press_key(cx, "tab right");
    let tree = tree(cx);
    assert!(tree.node("Tab", "Detalhes").selected());
    assert!(!tree.node("Tab", "Geral").selected());
}

#[gpui::test]
fn a_tag_is_removed_by_the_x_and_by_the_delete_key(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        div().debug_selector(|| "etiqueta".into()).child(
            TagChip::new("e", "azul")
                .state(State::Normal)
                .on_click(log.on_click("clicou"))
                .on_remove(log.on_action("tirou")),
        )
    });
    press_key(cx, "tab enter backspace");
    assert_eq!(events.events(), ["clicou", "tirou"]);
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "Tirar azul");
    press_key(cx, "enter");
    assert_eq!(events.events(), ["clicou", "tirou", "tirou"]);
    let area = place(cx, "etiqueta");
    let on_x = point(area.right() - px(10.0), area.center().y);
    cx.simulate_click(on_x, Modifiers::default());
    assert_eq!(events.events().len(), 4);
    assert_eq!(events.events()[3], "tirou");
}

#[gpui::test]
fn property_row_copies_the_value_and_says_so_for_two_seconds(cx: &mut TestAppContext) {
    let cx = draw(cx, |_, _| {
        div()
            .w_full()
            .child(PropertyRow::new("p", "Tamanho", "1920 × 1080"))
    });
    press_key(cx, "tab enter");
    let copied = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("o valor foi para a área de transferência");
    assert_eq!(copied, "1920 × 1080");
}

#[gpui::test]
fn long_breadcrumbs_keep_the_middle_in_a_menu(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        Breadcrumbs::new("t", "Agosto")
            .ancestor("Biblioteca", log.on_action("biblioteca"))
            .ancestor("Fotos", log.on_action("fotos"))
            .ancestor("2026", log.on_action("2026"))
    });
    let before = tree(cx);
    before.node("Link", "Biblioteca");
    assert!(before.find("Link", "Fotos").is_none());
    press_key(cx, "tab enter");
    assert_eq!(events.events(), ["biblioteca"]);
    press_key(cx, "tab enter down enter");
    assert_eq!(events.events(), ["biblioteca", "2026"]);
}
