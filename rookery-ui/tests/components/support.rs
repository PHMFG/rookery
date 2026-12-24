use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Pixels, Point,
    Render, Styled, TestAppContext, VisualTestContext, Window, div, px,
};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::Movimento;
use serde_json::Value;

type Desenho = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Palco {
    desenho: Desenho,
}

impl Render for Palco {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(40.0))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.0))
            .child((self.desenho)(janela, cx))
    }
}

pub fn montar<E: IntoElement + 'static>(
    cx: &mut TestAppContext,
    preparar: impl FnOnce(&mut Window, &mut App) -> Box<dyn Fn(&mut Window, &mut App) -> E>,
) -> &mut VisualTestContext {
    let cx = montar_sem_leitor(cx, preparar);
    cx.simulate_accessibility_activation();
    cx
}

pub fn montar_sem_leitor<E: IntoElement + 'static>(
    cx: &mut TestAppContext,
    preparar: impl FnOnce(&mut Window, &mut App) -> Box<dyn Fn(&mut Window, &mut App) -> E>,
) -> &mut VisualTestContext {
    cx.update(|cx| {
        rookery_ui::iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
        rookery_ui::trocar_movimento(cx, Movimento::Reduzido);
    });
    let (_, cx) = cx.add_window_view(|janela, cx| {
        let desenhar = preparar(janela, cx);
        Palco {
            desenho: Box::new(move |janela, cx| desenhar(janela, cx).into_any_element()),
        }
    });
    cx.update(|janela, _| janela.activate_window());
    cx
}

pub fn com_movimento(cx: &mut VisualTestContext) {
    cx.update(|_, cx| rookery_ui::trocar_movimento(cx, Movimento::Completo));
    cx.run_until_parked();
}

pub fn quadros_pedidos(cx: &mut VisualTestContext) -> usize {
    let pedidos = cx.update(|janela, cx| janela.simulate_next_frame(cx));
    cx.run_until_parked();
    pedidos
}

pub fn passar(cx: &mut VisualTestContext, tempo: Duration) {
    let quadro = Duration::from_millis(8);
    let mut passou = Duration::ZERO;
    while passou < tempo {
        cx.executor().advance_clock(quadro);
        passou += quadro;
        quadros_pedidos(cx);
    }
}

pub fn desenhar<E: IntoElement + 'static>(
    cx: &mut TestAppContext,
    desenho: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> &mut VisualTestContext {
    montar(cx, |_, _| Box::new(desenho))
}

pub fn guardar<T: 'static>(guardado: &Entity<T>, valor: T, cx: &mut App) {
    guardado.update(cx, |guardado, _| *guardado = valor);
    cx.refresh_windows();
}

#[derive(Clone, Default)]
pub struct Diario(Rc<RefCell<Vec<String>>>);

impl Diario {
    pub fn anotar(&self, fato: impl Into<String>) {
        self.0.borrow_mut().push(fato.into());
    }

    pub fn fatos(&self) -> Vec<String> {
        self.0.borrow().clone()
    }

    pub fn ao_clicar(
        &self,
        fato: &'static str,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let diario = self.clone();
        move |_, _, _| diario.anotar(fato)
    }

    pub fn ao_agir(&self, fato: &'static str) -> impl Fn(&mut Window, &mut App) + 'static {
        let diario = self.clone();
        move |_, _| diario.anotar(fato)
    }
}

pub fn teclar(cx: &mut VisualTestContext, teclas: &'static str) {
    for tecla in teclas.split(' ') {
        let keystroke = Keystroke::parse(tecla).expect("tecla conhecida");
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

pub fn lugar(cx: &mut VisualTestContext, marca: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(marca).expect("a peça marcada está na tela")
}

pub fn clicar(cx: &mut VisualTestContext, marca: &'static str) {
    let ponto = lugar(cx, marca).center();
    cx.simulate_click(ponto, Modifiers::default());
}

pub fn clicar_vezes(cx: &mut VisualTestContext, marca: &'static str, vezes: usize) {
    let ponto = lugar(cx, marca).center();
    clicar_em(cx, ponto, vezes);
}

pub fn clicar_em(cx: &mut VisualTestContext, position: Point<Pixels>, vezes: usize) {
    (1..=vezes).for_each(|vez| so_o_clique(cx, position, vez));
}

pub fn so_o_clique(cx: &mut VisualTestContext, position: Point<Pixels>, click_count: usize) {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count,
    });
}

#[derive(Clone, Debug)]
pub struct No {
    chave: String,
    dados: Value,
}

impl No {
    fn aria(&self, campo: &str) -> &Value {
        &self.dados["aria"][campo]
    }

    pub fn papel(&self) -> &str {
        self.aria("role").as_str().unwrap_or_default()
    }

    pub fn nome(&self) -> &str {
        self.aria("label").as_str().unwrap_or_default()
    }

    pub fn valor(&self) -> &str {
        self.aria("value").as_str().unwrap_or_default()
    }

    pub fn numero(&self) -> Option<f64> {
        self.aria("numeric_value").as_f64()
    }

    pub fn descricao(&self) -> &str {
        self.aria("description").as_str().unwrap_or_default()
    }

    pub fn ligado(&self) -> Option<&str> {
        self.aria("toggled").as_str()
    }

    pub fn escolhido(&self) -> bool {
        self.aria("selected").as_bool().unwrap_or_default()
    }

    pub fn lugar_na_lista(&self) -> Option<u64> {
        self.aria("position_in_set").as_u64()
    }

    pub fn expandido(&self) -> Option<bool> {
        self.aria("expanded").as_bool()
    }

    pub fn aceita(&self, acao: &str) -> bool {
        self.aria("on_action")
            .as_array()
            .is_some_and(|acoes| acoes.iter().any(|aceita| aceita == acao))
    }

    pub fn interativo(&self) -> bool {
        ["Click", "Focus", "SetValue"]
            .iter()
            .any(|acao| self.aceita(acao))
    }
}

#[derive(Debug)]
pub struct Arvore {
    dados: Value,
}

pub fn arvore(cx: &mut VisualTestContext) -> Arvore {
    cx.update(|janela, _| janela.refresh());
    cx.run_until_parked();
    arvore_do_ultimo_quadro(cx)
}

pub fn arvore_do_ultimo_quadro(cx: &mut VisualTestContext) -> Arvore {
    let json = cx
        .update(|janela, _| janela.debug_a11y_tree_json())
        .expect("a acessibilidade está ligada");
    Arvore {
        dados: serde_json::from_str(&json).expect("a árvore é um JSON"),
    }
}

impl Arvore {
    pub fn nos(&self) -> Vec<No> {
        let nos = self.dados["nodes"].as_object().expect("a árvore tem nós");
        nos.iter()
            .map(|(chave, dados)| No {
                chave: chave.clone(),
                dados: dados.clone(),
            })
            .collect()
    }

    pub fn achar(&self, papel: &str, nome: &str) -> Option<No> {
        self.nos()
            .into_iter()
            .find(|no| no.papel() == papel && no.nome() == nome)
    }

    pub fn no(&self, papel: &str, nome: &str) -> No {
        let achado = self.achar(papel, nome);
        let presentes = self.nos();
        assert!(
            achado.is_some(),
            "sem {papel} {nome:?} em {:#?}",
            presentes
                .iter()
                .map(|no| (no.papel(), no.nome()))
                .collect::<Vec<_>>()
        );
        achado.expect("a peça está na árvore")
    }

    pub fn em_foco(&self) -> No {
        let chave = ["active_descendant_focus", "gpui_focus"]
            .iter()
            .find_map(|campo| self.dados[campo].as_str())
            .expect("há uma peça em foco");
        self.nos()
            .into_iter()
            .find(|no| no.chave == chave)
            .expect("a peça em foco está na árvore")
    }

    pub fn nome_em_foco(&self) -> String {
        self.em_foco().nome().to_owned()
    }
}
