use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px, size,
};
use rookery_tokens::{ColorMode, duration, neutral};
use rookery_ui::{
    Abas, Acervo, AreaDeSoltar, Aviso, Avisos, Botao, BotaoDeIcone, Campo, CartaoDeItem,
    CartaoEmEspera, Chave, ComMenu, ComTema, Dialogo, Eixo, Etiqueta, EventoDoMosaico, Fila, Icone,
    Interruptor, ItemDeMenu, ItemDeNavegacao, MarcaDeSelecao, Marcacao, Menu, Moldura, Mosaico,
    Movimento, Palco, Placa, Previa, Progresso, Quadro, Resposta, Segmentado, Selecao, Trinado,
    Vista, migrar, trocar_modo, trocar_movimento,
};

use crate::support::{
    Diario, arvore, clicar, com_movimento, desenhar, guardar, lugar, montar, montar_sem_leitor,
    passar, quadros_pedidos, teclar,
};

const MUITO: Duration = Duration::from_secs(3);

#[gpui::test]
fn parada_a_tela_nao_pede_quadros(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .child(Botao::novo("a", "Importar"))
            .child(BotaoDeIcone::novo("b", Icone::Estrela, "Favorito").brilhar())
            .child(Interruptor::novo("c", "Som", Chave::Ligada))
            .child(MarcaDeSelecao::nova("d", "Todos", Marcacao::Marcada))
            .child(Segmentado::novo("e", "Vista", 1).opcao("Um").opcao("Dois"))
            .child(Abas::novas("f", "Partes", 0).aba("Um").aba("Dois"))
            .child(Progresso::novo("g", "Importando", 0.4))
            .child(CartaoDeItem::novo("h", "gralha", "PNG", div().h(px(40.0))))
            .child(AreaDeSoltar::nova("i", "Soltar"))
            .child(Fila::nova("j", Eixo::Deitado).peca(
                "k",
                neutral::N100,
                Etiqueta::nova("k", "azul"),
            ))
    });
    com_movimento(cx);
    passar(cx, MUITO);
    assert_eq!(quadros_pedidos(cx), 0);
}

#[gpui::test]
fn o_hover_pede_quadros_e_depois_para(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Botao::novo("a", "Importar"))
    });
    com_movimento(cx);
    let meio = lugar(cx, "botao").center();
    cx.simulate_mouse_move(meio, None, Modifiers::default());
    assert!(quadros_pedidos(cx) > 0);
    passar(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(quadros_pedidos(cx), 0);
    cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::default());
    assert!(quadros_pedidos(cx) > 0);
    passar(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(quadros_pedidos(cx), 0);
}

#[gpui::test]
fn com_movimento_reduzido_nada_pede_quadros(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Botao::novo("a", "Importar"))
            .child(CartaoEmEspera::novo("b", 80.0).dizer("Procurando"))
            .child(Trinado::novo("c", "Pensando", [neutral::N300; 3]))
    });
    clicar(cx, "botao");
    cx.executor().advance_clock(MUITO);
    cx.run_until_parked();
    assert_eq!(quadros_pedidos(cx), 0);
}

#[gpui::test]
fn a_espera_para_quando_a_janela_perde_o_foco(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        CartaoEmEspera::novo("b", 80.0).dizer("Procurando")
    });
    com_movimento(cx);
    assert_eq!(quadros_pedidos(cx), 0, "nada aparece antes de meio segundo");
    passar(cx, Duration::from_secs(1));
    assert!(quadros_pedidos(cx) > 0);
    cx.deactivate_window();
    passar(cx, duration::BEAT * 3);
    assert_eq!(quadros_pedidos(cx), 0);
    cx.update(|janela, _| janela.activate_window());
    passar(cx, duration::BEAT);
    assert!(quadros_pedidos(cx) > 0);
}

#[gpui::test]
fn o_comando_roda_no_clique_e_nao_espera_o_movimento(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let cx = montar(cx, move |_, cx| {
        let anotar = diario.ao_agir("abriu");
        let entradas = [ItemDeMenu::novo("Abrir").ao_escolher(anotar).into()];
        let menu = cx.new(|cx| Menu::novo("Ações", entradas, cx));
        Box::new(move |_, _| {
            let gatilho = Botao::novo("m", "Ações").ao_clicar(Menu::alternador(&menu));
            div()
                .debug_selector(|| "gatilho".into())
                .child(ComMenu::novo(gatilho, &menu))
        })
    });
    com_movimento(cx);
    clicar(cx, "gatilho");
    let botao = lugar(cx, "gatilho");
    let primeiro = botao.bottom_left() + point(px(40.0), px(4.0 + 5.0 + 14.0));
    cx.simulate_click(primeiro, Modifiers::default());
    assert_eq!(fatos.fatos(), ["abriu"]);
}

#[gpui::test]
fn aviso_fechado_sai_da_arvore_e_termina_de_descer(cx: &mut TestAppContext) {
    let mut guardados = None;
    let cx = montar(cx, |_, cx| {
        let avisos = cx.new(Avisos::novos);
        guardados = Some(avisos.clone());
        Box::new(move |_, _| div().size_full().child(avisos.clone()))
    });
    let avisos = guardados.expect("os avisos foram montados");
    com_movimento(cx);
    cx.update(|janela, cx| {
        avisos.update(cx, |avisos, cx| {
            avisos.mostrar(Aviso::novo("3 itens movidos."), janela, cx);
        });
    });
    arvore(cx).no("Status", "3 itens movidos.");
    passar(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(quadros_pedidos(cx), 0);
    cx.update(|janela, cx| avisos.update(cx, |avisos, cx| avisos.fechar(janela, cx)));
    assert!(arvore(cx).achar("Status", "3 itens movidos.").is_none());
    assert!(quadros_pedidos(cx) > 0);
    passar(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(quadros_pedidos(cx), 0);
}

#[gpui::test]
fn o_dialogo_aceita_o_clique_antes_de_terminar_de_abrir(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardado = None;
    let cx = montar(cx, |_, cx| {
        let dialogo = cx.new(|cx| Dialogo::novo("Criar?", "Aparece na barra.", "Criar", cx));
        cx.subscribe(&dialogo, move |_, resposta: &Resposta, _| {
            diario.anotar(format!("{resposta:?}"));
        })
        .detach();
        guardado = Some(dialogo.clone());
        Box::new(move |_, _| div().size_full().child(dialogo.clone()))
    });
    let dialogo = guardado.expect("o diálogo foi montado");
    com_movimento(cx);
    cx.update(|janela, cx| dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx)));
    let tela = cx.update(|janela, _| janela.viewport_size());
    let canto_do_painel = point(tela.width / 2.0 + px(220.0), tela.height / 2.0);
    let confirmar = canto_do_painel + point(px(-40.0), px(28.0));
    cx.simulate_click(confirmar, Modifiers::default());
    assert_eq!(fatos.fatos(), ["Confirmou"]);
}

#[gpui::test]
fn a_previa_abre_a_foto_da_tela_e_devolve_o_foco_ao_fechar(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    com_movimento(cx);
    let previa = cx.update(|_, cx| cx.new(Previa::nova));
    cx.update(|janela, cx| {
        assert!(
            mosaico.read(cx).foto(90).is_none(),
            "fora da tela não há foto"
        );
        let foto = mosaico.read(cx).foto(1).expect("a foto está na tela");
        previa.update(cx, |previa, cx| previa.abrir(foto, janela, cx));
        assert!(previa.read(cx).aberta());
        assert!(!mosaico.focus_handle(cx).is_focused(janela));
        previa.update(cx, |previa, cx| previa.fechar(janela, cx));
        assert!(!previa.read(cx).aberta());
        assert!(mosaico.focus_handle(cx).is_focused(janela));
    });
}

struct Fotos {
    nomes: Vec<usize>,
}

impl Fotos {
    fn novas(nomes: impl IntoIterator<Item = usize>) -> Arc<Self> {
        Arc::new(Self {
            nomes: nomes.into_iter().collect(),
        })
    }
}

impl Acervo for Fotos {
    fn total(&self) -> usize {
        self.nomes.len()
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
        format!("foto {}", self.nomes[indice])
    }

    fn formato(&self, _indice: usize) -> String {
        "PNG".to_owned()
    }
}

fn com_mosaico(cx: &mut TestAppContext) -> (Entity<Mosaico>, Diario, &mut VisualTestContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardado = None;
    let cx = montar(cx, |janela, cx| {
        let mosaico = cx.new(|cx| Mosaico::novo(Fotos::novas(0..100), cx));
        cx.subscribe(&mosaico, move |mosaico, evento, cx| {
            if *evento == EventoDoMosaico::MudouSelecao {
                let escolhidos: Vec<_> = mosaico.read(cx).selecao().indices().collect();
                diario.anotar(format!("{escolhidos:?}"));
            }
        })
        .detach();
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
    (guardado.expect("o mosaico foi montado"), fatos, cx)
}

fn no_mosaico(cx: &mut VisualTestContext, x: f32, y: f32) -> Point<Pixels> {
    lugar(cx, "mosaico").origin + point(px(x), px(y))
}

#[gpui::test]
fn excluir_troca_o_acervo_na_hora_e_o_clique_acha_o_vizinho(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    com_movimento(cx);
    cx.update(|_, cx| {
        mosaico.update(cx, |mosaico, cx| {
            mosaico.excluir(&Selecao::so(0), Fotos::novas(1..100), cx);
        });
    });
    assert!(arvore(cx).achar("ListBoxOption", "foto 0").is_none());
    let onde_estava_a_segunda = no_mosaico(cx, 300.0, 100.0);
    cx.simulate_click(onde_estava_a_segunda, Modifiers::default());
    assert_eq!(fatos.fatos(), ["[0]"]);
    passar(cx, MUITO);
    assert_eq!(quadros_pedidos(cx), 0);
    let onde_ela_esta = no_mosaico(cx, 100.0, 100.0);
    cx.simulate_click(onde_ela_esta, Modifiers::default());
    assert_eq!(fatos.fatos(), ["[0]"]);
}

#[gpui::test]
fn farejar_deixa_clicar_no_que_combina_antes_de_rearrumar(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    com_movimento(cx);
    cx.update(|_, cx| {
        mosaico.update(cx, |mosaico, cx| {
            let pares: Vec<usize> = (0..100).step_by(2).collect();
            mosaico.farejar(Fotos::novas(pares), |novo| Some(novo * 2), cx);
        });
    });
    let terceira = no_mosaico(cx, 500.0, 100.0);
    cx.simulate_click(terceira, Modifiers::default());
    assert_eq!(fatos.fatos(), ["[1]"]);
    let segunda = no_mosaico(cx, 300.0, 100.0);
    cx.simulate_click(segunda, Modifiers::default());
    assert_eq!(fatos.fatos(), ["[1]", "[]"]);
    passar(cx, MUITO);
    assert_eq!(quadros_pedidos(cx), 0);
    cx.simulate_click(segunda, Modifiers::default());
    assert_eq!(fatos.fatos().last().map(String::as_str), Some("[1]"));
}

#[gpui::test]
fn trocar_para_lista_anda_e_para_com_uma_linha_por_item(cx: &mut TestAppContext) {
    let (mosaico, fatos, cx) = com_mosaico(cx);
    com_movimento(cx);
    cx.update(|_, cx| {
        mosaico.update(cx, |mosaico, cx| mosaico.trocar_vista(Vista::Lista, cx));
    });
    assert!(quadros_pedidos(cx) > 0);
    passar(cx, Duration::from_secs(1));
    assert_eq!(quadros_pedidos(cx), 0);
    let terceira_linha = no_mosaico(cx, 400.0, 12.0 + 36.0 * 2.5);
    cx.simulate_click(terceira_linha, Modifiers::default());
    assert_eq!(fatos.fatos(), ["[2]"]);
    teclar(cx, "down down");
    assert_eq!(fatos.fatos().last().map(String::as_str), Some("[4]"));
}

#[gpui::test]
fn arrastar_do_vao_escolhe_quem_o_retangulo_toca(cx: &mut TestAppContext) {
    let (mosaico, _, cx) = com_mosaico(cx);
    let escolhidos = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| mosaico.read(cx).selecao().indices().collect::<Vec<_>>())
    };
    let vao = no_mosaico(cx, 5.0, 5.0);
    cx.simulate_mouse_down(vao, MouseButton::Left, Modifiers::default());
    let ate = no_mosaico(cx, 300.0, 100.0);
    cx.simulate_mouse_move(ate, MouseButton::Left, Modifiers::default());
    assert_eq!(escolhidos(cx), [0, 1]);
    let mais = no_mosaico(cx, 300.0, 300.0);
    cx.simulate_mouse_move(mais, MouseButton::Left, Modifiers::default());
    assert_eq!(escolhidos(cx), [0, 1, 3, 4]);
    let menos = no_mosaico(cx, 100.0, 100.0);
    cx.simulate_mouse_move(menos, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(menos, MouseButton::Left, Modifiers::default());
    assert_eq!(escolhidos(cx), [0]);
    cx.simulate_mouse_move(mais, None, Modifiers::default());
    assert_eq!(escolhidos(cx), [0]);
}

#[gpui::test]
fn trocar_o_tema_nao_perde_o_foco_nem_age_duas_vezes(cx: &mut TestAppContext) {
    let diario = Diario::default();
    let fatos = diario.clone();
    let mut guardado = None;
    let cx = montar_sem_leitor(cx, |janela, cx| {
        let campo = cx.new(|cx| Campo::novo("Nome", cx));
        campo.focus_handle(cx).focus(janela, cx);
        let tela = cx.new(|_| Tela {
            campo: campo.clone(),
            diario,
        });
        guardado = Some(campo);
        let palco = cx.new(|cx| Palco::novo(tela, janela, cx));
        Box::new(move |_, _| div().size(px(400.0)).child(palco.clone()))
    });
    let campo = guardado.expect("o campo foi montado");
    com_movimento(cx);
    cx.update(|_, cx| trocar_modo(cx, ColorMode::Dark));
    cx.run_until_parked();
    assert!(quadros_pedidos(cx) > 0);
    cx.simulate_input("oi");
    assert_eq!(cx.update(|_, cx| campo.read(cx).texto(cx).to_owned()), "oi");
    clicar(cx, "botao");
    assert_eq!(fatos.fatos(), ["clicou"]);
    passar(cx, duration::CROSSING + duration::BEAT * 2);
    assert_eq!(quadros_pedidos(cx), 0);
    assert_eq!(cx.update(|_, cx| cx.tema().mode), ColorMode::Dark);
}

struct Tela {
    campo: Entity<Campo>,
    diario: Diario,
}

impl gpui::Render for Tela {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child(self.campo.clone())
            .child(
                div()
                    .debug_selector(|| "botao".into())
                    .child(Botao::novo("b", "Clicar").ao_clicar(self.diario.ao_clicar("clicou"))),
            )
    }
}

#[gpui::test]
fn a_contagem_da_pasta_so_muda_quando_as_celulas_pousam(cx: &mut TestAppContext) {
    let contagem = cx.new(|_| "8");
    let guardada = contagem.clone();
    let cx = montar(cx, move |janela, cx| {
        let barra = cx.new(|_| Barra { contagem: guardada });
        let palco = cx.new(|cx| Palco::novo(barra, janela, cx));
        Box::new(move |_, _| div().size(px(400.0)).child(palco.clone()))
    });
    com_movimento(cx);
    let contada =
        |cx: &mut VisualTestContext| arvore(cx).no("Button", "Viagens").valor().to_owned();
    assert_eq!(contada(cx), "8");
    cx.update(|janela, cx| {
        let cartao = Bounds::new(point(px(200.0), px(200.0)), size(px(100.0), px(80.0)));
        migrar(cartao, "viagens", [neutral::N300; 3], janela, cx);
        guardar(&contagem, "9", cx);
    });
    assert_eq!(contada(cx), "8");
    passar(cx, duration::CROSSING + duration::BEAT);
    assert_eq!(contada(cx), "9");
    passar(cx, duration::NOTICE * 2 + duration::BEAT);
    assert_eq!(quadros_pedidos(cx), 0);
}

struct Barra {
    contagem: Entity<&'static str>,
}

impl gpui::Render for Barra {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div().size_full().child(
            ItemDeNavegacao::novo("viagens", Icone::Pasta, "Viagens")
                .contagem(*self.contagem.read(cx)),
        )
    }
}

#[gpui::test]
fn recolher_a_lateral_anda_e_tira_a_barra_da_arvore(cx: &mut TestAppContext) {
    use rookery_ui::Coluna;
    let coluna = cx.new(|_| Coluna::Aberta);
    let guardada = coluna.clone();
    let cx = montar(cx, move |_, _| {
        Box::new(move |_, cx| {
            let moldura = Moldura::nova(Placa::nova("galeria"), div())
                .na_barra(ItemDeNavegacao::novo("tudo", Icone::Biblioteca, "Tudo"))
                .coluna_lateral(*guardada.read(cx));
            div().absolute().inset_0().child(moldura)
        })
    });
    cx.simulate_resize(size(px(1200.0), px(600.0)));
    com_movimento(cx);
    let barra =
        |cx: &mut VisualTestContext| arvore(cx).achar("Navigation", "Barra lateral").is_some();
    assert!(barra(cx));
    cx.update(|_, cx| guardar(&coluna, Coluna::Recolhida, cx));
    assert!(quadros_pedidos(cx) > 0);
    passar(cx, duration::RESPONSE + duration::BEAT);
    assert_eq!(quadros_pedidos(cx), 0);
    assert!(!barra(cx));
}

#[gpui::test]
fn o_app_pode_forcar_o_movimento(cx: &mut TestAppContext) {
    let cx = desenhar(cx, |_, _| {
        div()
            .debug_selector(|| "botao".into())
            .child(Botao::novo("a", "Importar"))
    });
    for (movimento, anda) in [(Movimento::Completo, true), (Movimento::Reduzido, false)] {
        cx.update(|_, cx| trocar_movimento(cx, movimento));
        cx.simulate_mouse_move(point(px(1.0), px(1.0)), None, Modifiers::default());
        passar(cx, MUITO);
        let meio = lugar(cx, "botao").center();
        cx.simulate_mouse_move(meio, None, Modifiers::default());
        assert_eq!(quadros_pedidos(cx) > 0, anda, "{movimento:?}");
    }
}
