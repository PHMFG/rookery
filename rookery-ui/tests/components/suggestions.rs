use gpui::{
    AppContext, Bounds, Entity, Focusable, InteractiveElement, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, MouseButton, ParentElement, Pixels, Point, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};
use rookery_ui::{
    Botao, CampoComSugestoes, Dialogo, EventoDasSugestoes, Pedido, Resposta, Sugestao,
};

use crate::support::{Arvore, Diario, arvore, lugar, montar, teclar};

type Assuntos = CampoComSugestoes<u32>;

const LARGURA: f32 = 240.0;
const LINHA: f32 = 28.0;
const TRES: [(u32, &str); 3] = [(1, "janela"), (2, "jantar"), (3, "jardim")];

struct Cena {
    campo: Entity<Assuntos>,
    pedidos: Entity<Vec<Pedido>>,
    diario: Diario,
}

impl Cena {
    fn montar(cx: &mut TestAppContext) -> (Self, &mut VisualTestContext) {
        Self::a(cx, 0.0)
    }

    fn a(cx: &mut TestAppContext, descida: f32) -> (Self, &mut VisualTestContext) {
        let (diario, mut cena) = (Diario::default(), None);
        let cx = montar(cx, |janela, cx| {
            let campo = cx.new(|cx| Assuntos::novo("Assunto", janela, cx));
            let pedidos = cx.new(|_| Vec::new());
            let (fatos, chegaram) = (diario.clone(), pedidos.clone());
            cx.subscribe(&campo, move |_, evento, cx| match evento {
                EventoDasSugestoes::Mudou(pedido) => {
                    chegaram.update(cx, |pedidos, _| pedidos.push(pedido.clone()));
                }
                EventoDasSugestoes::Escolheu(chave) => fatos.anotar(format!("escolheu {chave}")),
                EventoDasSugestoes::Confirmou(texto) => fatos.anotar(format!("criou {texto}")),
            })
            .detach();
            campo.focus_handle(cx).focus(janela, cx);
            cena = Some(Self {
                campo: campo.clone(),
                pedidos,
                diario: diario.clone(),
            });
            Box::new(move |_, _| {
                div()
                    .w(px(LARGURA))
                    .flex()
                    .flex_col()
                    .gap(px(400.0))
                    .child(
                        div()
                            .mt(px(descida))
                            .debug_selector(|| "campo".into())
                            .child(campo.clone()),
                    )
                    .child(
                        div().debug_selector(|| "outro".into()).child(
                            Botao::novo("outro", "Outro").ao_clicar(diario.ao_clicar("outro")),
                        ),
                    )
            })
        });
        (cena.expect("a cena foi montada"), cx)
    }

    fn pedido(&self, cx: &mut VisualTestContext) -> Pedido {
        cx.update(|_, cx| self.pedidos.read(cx).last().cloned())
            .expect("o campo pediu opções")
    }

    fn responder(
        &self,
        pedido: &Pedido,
        opcoes: &[(u32, &'static str)],
        cx: &mut VisualTestContext,
    ) {
        let opcoes = opcoes
            .iter()
            .map(|(chave, nome)| Sugestao::nova(*chave, *nome));
        self.campo
            .update(cx, |campo, cx| campo.sugerir(pedido, opcoes, cx));
        cx.run_until_parked();
    }

    fn escrever(&self, texto: &str, opcoes: &[(u32, &'static str)], cx: &mut VisualTestContext) {
        cx.simulate_input(texto);
        let pedido = self.pedido(cx);
        self.responder(&pedido, opcoes, cx);
    }

    fn texto(&self, cx: &mut VisualTestContext) -> String {
        cx.update(|_, cx| self.campo.read(cx).texto(cx).to_owned())
    }

    fn com_foco(&self, cx: &mut VisualTestContext) -> bool {
        cx.update(|janela, cx| self.campo.focus_handle(cx).is_focused(janela))
    }
}

fn opcoes_ditas(arvore: &Arvore) -> Vec<String> {
    let mut opcoes: Vec<_> = arvore
        .nos()
        .into_iter()
        .filter(|no| no.papel() == "ListBoxOption")
        .map(|no| (no.lugar_na_lista(), no.nome().to_owned()))
        .collect();
    opcoes.sort();
    opcoes.into_iter().map(|(_, nome)| nome).collect()
}

fn aberta(cx: &mut VisualTestContext) -> bool {
    let arvore = arvore(cx);
    let aberta = arvore.no("EditableComboBox", "Assunto").expandido() == Some(true);
    assert_eq!(aberta, arvore.achar("ListBox", "Assunto").is_some());
    aberta
}

fn linha(indice: usize, cx: &mut VisualTestContext) -> Point<Pixels> {
    let campo: Bounds<Pixels> = lugar(cx, "campo");
    campo.bottom_left() + point(px(40.0), px(9.0 + LINHA * (indice as f32 + 0.5)))
}

fn mover(ponto: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(ponto, None, Modifiers::default());
}

fn segurar_enter(cx: &mut VisualTestContext) {
    let keystroke = Keystroke::parse("enter").expect("tecla conhecida");
    for is_held in [false, true, true] {
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held,
            prefer_character_input: false,
        });
    }
    cx.simulate_event(KeyUpEvent { keystroke });
}

#[gpui::test]
fn setas_e_enter_escolhem_sem_o_foco_sair_do_texto(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    assert_eq!(cena.pedido(cx).texto(), "ja");
    assert_eq!(arvore(cx).nome_em_foco(), "Assunto");
    teclar(cx, "down down");
    assert_eq!(arvore(cx).nome_em_foco(), "jantar");
    assert!(cena.com_foco(cx));
    teclar(cx, "enter");
    assert_eq!(cena.diario.fatos(), ["escolheu 2"]);
    assert_eq!(cena.texto(cx), "jantar");
    assert!(!aberta(cx) && cena.com_foco(cx));
}

#[gpui::test]
fn nada_vem_em_destaque_e_enter_confirma_o_que_foi_escrito(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let parado = linha(0, cx);
    mover(parado, cx);
    cena.escrever("r", &TRES, cx);
    teclar(cx, "enter");
    assert_eq!(cena.diario.fatos(), ["criou jar"]);
    assert!(!aberta(cx));
}

#[gpui::test]
fn letra_nova_tira_o_destaque(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    teclar(cx, "down");
    cx.simulate_input("r");
    teclar(cx, "enter");
    assert_eq!(cena.diario.fatos(), ["criou jar"]);
}

#[gpui::test]
fn resposta_atrasada_e_recusada(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cx.simulate_input("ja");
    let antigo = cena.pedido(cx);
    cx.simulate_input("r");
    cena.responder(&antigo, &TRES, cx);
    assert!(!aberta(cx));
    let atual = cena.pedido(cx);
    cena.responder(&atual, &TRES[2..], cx);
    cena.responder(&antigo, &TRES, cx);
    assert_eq!(opcoes_ditas(&arvore(cx)), ["jardim"]);
}

#[gpui::test]
fn depois_de_fechar_so_a_proxima_letra_abre(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let pedido = cena.pedido(cx);
    teclar(cx, "escape");
    cena.responder(&pedido, &TRES, cx);
    assert!(!aberta(cx));
    cena.escrever("r", &TRES, cx);
    assert!(aberta(cx));
    let pedido = cena.pedido(cx);
    teclar(cx, "down enter");
    cena.responder(&pedido, &TRES, cx);
    assert!(!aberta(cx));
}

#[gpui::test]
fn destaque_segue_a_opcao_e_sai_com_ela(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let pedido = cena.pedido(cx);
    teclar(cx, "down down");
    cena.responder(&pedido, &[(9, "jaca"), (1, "janela"), (2, "jantar")], cx);
    assert_eq!(arvore(cx).nome_em_foco(), "jantar");
    cena.responder(&pedido, &TRES[..1], cx);
    assert_eq!(arvore(cx).nome_em_foco(), "Assunto");
    teclar(cx, "enter");
    assert!(cena.diario.fatos().is_empty());
    teclar(cx, "enter");
    assert_eq!(cena.diario.fatos(), ["criou ja"]);
}

#[gpui::test]
fn lista_que_esvazia_com_destaque_nao_cria_um_texto_no_enter(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let pedido = cena.pedido(cx);
    teclar(cx, "down");
    cena.responder(&pedido, &[], cx);
    assert!(!aberta(cx));
    teclar(cx, "enter");
    assert!(cena.diario.fatos().is_empty());
}

#[gpui::test]
fn enter_segurado_escolhe_uma_vez_so(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    teclar(cx, "down");
    segurar_enter(cx);
    assert_eq!(cena.diario.fatos(), ["escolheu 1"]);
}

#[gpui::test]
fn enter_segurado_confirma_o_texto_uma_vez_so(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cx.simulate_input("ja");
    segurar_enter(cx);
    assert_eq!(cena.diario.fatos(), ["criou ja"]);
    teclar(cx, "enter");
    assert_eq!(cena.diario.fatos().len(), 2);
}

#[gpui::test]
fn clique_escolhe_sem_tirar_o_foco(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let segunda = linha(1, cx);
    cx.simulate_click(segunda, Modifiers::default());
    assert_eq!(cena.diario.fatos(), ["escolheu 2"]);
    assert!(cena.com_foco(cx));
}

#[gpui::test]
fn soltar_o_mouse_em_outra_opcao_nao_escolhe(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let (pedido, primeira) = (cena.pedido(cx), linha(0, cx));
    cx.simulate_mouse_down(primeira, MouseButton::Left, Modifiers::default());
    cena.responder(&pedido, &TRES[1..], cx);
    cx.simulate_mouse_up(primeira, MouseButton::Left, Modifiers::default());
    assert!(cena.diario.fatos().is_empty());
    assert!(aberta(cx));
}

#[gpui::test]
fn clique_fora_fecha_a_lista_e_vale_onde_caiu(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let outro = lugar(cx, "outro").center();
    cx.simulate_click(outro, Modifiers::default());
    assert_eq!(cena.diario.fatos(), ["outro"]);
    assert!(!aberta(cx));
}

#[gpui::test]
fn clique_em_area_vazia_fecha_a_lista_e_o_foco_fica(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    let vazio = lugar(cx, "campo").top_right() + point(px(200.0), px(0.0));
    cx.simulate_click(vazio, Modifiers::default());
    assert!(!aberta(cx) && cena.com_foco(cx));
}

#[gpui::test]
fn tab_fecha_a_lista_e_vai_para_a_proxima_peca(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    teclar(cx, "down tab");
    assert_eq!(arvore(cx).nome_em_foco(), "Outro");
    teclar(cx, "shift-tab");
    let pedido = cena.pedido(cx);
    cena.responder(&pedido, &TRES, cx);
    assert!(!aberta(cx));
    assert!(cena.diario.fatos().is_empty());
}

#[gpui::test]
fn com_a_lista_fechada_as_setas_andam_no_texto(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cx.simulate_input("ja");
    teclar(cx, "up");
    cx.simulate_input("a");
    teclar(cx, "down");
    cx.simulate_input("z");
    assert_eq!(cena.texto(cx), "ajaz");
}

#[gpui::test]
fn trocar_o_texto_pelo_app_nao_pede_opcoes(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cena.escrever("ja", &TRES, cx);
    cena.campo
        .update(cx, |campo, cx| campo.trocar_texto("", cx));
    assert!(!aberta(cx));
    assert_eq!(cx.update(|_, cx| cena.pedidos.read(cx).len()), 2);
}

#[gpui::test]
fn esc_e_enter_da_lista_nao_chegam_ao_dialogo(cx: &mut TestAppContext) {
    let (diario, mut pecas) = (Diario::default(), None);
    let fatos = diario.clone();
    let cx = montar(cx, |janela, cx| {
        let campo = cx.new(|cx| Assuntos::novo("Assunto", janela, cx));
        let dialogo = cx.new(|cx| {
            Dialogo::novo("Juntar?", "Os dois viram um.", "Juntar", cx)
                .conteudo(campo.clone(), Some(campo.focus_handle(cx)))
        });
        cx.subscribe(&campo, |campo, evento, cx| {
            if let EventoDasSugestoes::Mudou(pedido) = evento {
                campo.update(cx, |campo, cx| {
                    campo.sugerir(
                        pedido,
                        TRES.map(|(chave, nome)| Sugestao::nova(chave, nome)),
                        cx,
                    );
                });
            }
        })
        .detach();
        cx.subscribe(&dialogo, move |_, resposta: &Resposta, _| {
            diario.anotar(format!("{resposta:?}"));
        })
        .detach();
        dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
        pecas = Some((campo, dialogo.clone()));
        Box::new(move |_, _| div().child(dialogo.clone()))
    });
    let (campo, _) = pecas.expect("o diálogo foi montado");
    cx.run_until_parked();
    cx.simulate_input("ja");
    teclar(cx, "escape");
    assert!(fatos.fatos().is_empty());
    cx.simulate_input("n");
    teclar(cx, "down enter");
    assert!(fatos.fatos().is_empty());
    assert_eq!(
        cx.update(|_, cx| campo.read(cx).texto(cx).to_owned()),
        "janela"
    );
    teclar(cx, "escape");
    assert_eq!(fatos.fatos(), ["Cancelou"]);
}

#[gpui::test]
fn leitor_ouve_uma_lista_so_com_a_contagem_e_o_lugar(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    cx.simulate_input("ja");
    assert_eq!(
        arvore(cx).no("EditableComboBox", "Assunto").expandido(),
        Some(false)
    );
    let pedido = cena.pedido(cx);
    let opcoes = [
        Sugestao::nova(1, "janela").numero(12),
        Sugestao::nova(2, "jantar"),
    ];
    cena.campo
        .update(cx, |campo, cx| campo.sugerir(&pedido, opcoes, cx));
    teclar(cx, "down");
    let arvore = arvore(cx);
    let papeis = |papel| arvore.nos().iter().filter(|no| no.papel() == papel).count();
    assert_eq!((papeis("ListBox"), papeis("ListBoxOption")), (1, 2));
    assert_eq!(
        arvore.no("EditableComboBox", "Assunto").descricao(),
        "2 sugestões"
    );
    assert_eq!(arvore.no("Status", "").valor(), "2 sugestões");
    assert_eq!(arvore.em_foco().descricao(), "12, opção 1 de 2");
    assert_eq!(
        arvore.no("ListBoxOption", "jantar").descricao(),
        "opção 2 de 2"
    );
}

fn muitas(cx: &mut VisualTestContext, cena: &Cena) {
    cx.simulate_input("a");
    let pedido = cena.pedido(cx);
    let opcoes = (1..=100).map(|chave| Sugestao::nova(chave, format!("assunto {chave}")));
    cena.campo
        .update(cx, |campo, cx| campo.sugerir(&pedido, opcoes, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn lista_longa_mostra_oito_e_rola_ate_a_opcao_em_destaque(cx: &mut TestAppContext) {
    let (cena, cx) = Cena::montar(cx);
    muitas(cx, &cena);
    assert_eq!(opcoes_ditas(&arvore(cx)).len(), 8);
    let mudas = |cx| arvore(cx).nos().iter().all(|no| no.papel() != "ScrollBar");
    assert!(mudas(cx));
    let (oitava, nona) = (linha(7, cx), linha(8, cx));
    teclar(cx, "up");
    assert_eq!(arvore(cx).nome_em_foco(), "assunto 100");
    assert_eq!(opcoes_ditas(&arvore(cx))[0], "assunto 93");
    cx.simulate_click(oitava, Modifiers::default());
    assert_eq!(cena.diario.fatos(), ["escolheu 100"]);
    muitas(cx, &cena);
    teclar(cx, "up");
    muitas(cx, &cena);
    assert_eq!(opcoes_ditas(&arvore(cx))[0], "assunto 1");
    cx.simulate_click(nona, Modifiers::default());
    assert_eq!(cena.diario.fatos(), ["escolheu 100"]);
}

#[gpui::test]
fn sem_espaco_embaixo_a_lista_abre_em_cima(cx: &mut TestAppContext) {
    let (_, tela) = Cena::montar(cx);
    let altura = tela.update(|janela, _| janela.viewport_size().height);
    let (cena, cx) = Cena::a(cx, f32::from(altura) - 100.0);
    cena.escrever("ja", &TRES, cx);
    let topo = lugar(cx, "campo").origin;
    let ultima = topo + point(px(40.0), px(-9.0 - LINHA / 2.0));
    cx.simulate_click(ultima, Modifiers::default());
    assert_eq!(cena.diario.fatos(), ["escolheu 3"]);
}
