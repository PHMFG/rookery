use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div,
};
use rookery::tokens::{Brand, ColorMode, neutral};
use rookery::ui::{Acervo, EventoDoMosaico, Mosaico, Quadro, iniciar};

struct Fotos;

impl Acervo for Fotos {
    fn total(&self) -> usize {
        3
    }

    fn quadro(&self, _: usize) -> Quadro {
        Quadro {
            largura: 4.0,
            altura: 3.0,
            cor: neutral::N300,
        }
    }

    fn miniatura(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

struct Tela {
    mosaico: Entity<Mosaico>,
    do_menu: Vec<usize>,
}

impl Tela {
    fn nova(cx: &mut Context<Self>) -> Self {
        let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Fotos), cx));
        cx.subscribe(&mosaico, |tela, mosaico, evento, cx| {
            if let EventoDoMosaico::PediuMenu(_) = evento {
                tela.do_menu = mosaico.read(cx).selecao().indices().collect();
            }
        })
        .detach();
        Self {
            mosaico,
            do_menu: Vec::new(),
        }
    }
}

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.mosaico.clone())
    }
}

fn clicar(
    tela: &Entity<Tela>,
    botao: MouseButton,
    teclas: Modifiers,
    foto: usize,
    cx: &mut VisualTestContext,
) {
    let foto = cx.update(|_, cx| tela.read(cx).mosaico.read(cx).foto(foto));
    let meio = foto.expect("a foto está na tela").origem().center();
    cx.simulate_mouse_down(meio, botao, teclas);
    cx.simulate_mouse_up(meio, botao, teclas);
    cx.run_until_parked();
}

#[gpui::test]
fn o_menu_vale_para_a_foto_embaixo_do_mouse_ou_para_todas_as_escolhidas(cx: &mut TestAppContext) {
    cx.update(|cx| iniciar(cx, Brand::NEUTRAL, ColorMode::Light))
        .expect("as fontes vêm no pacote");
    let (tela, cx) = cx.add_window_view(|_, cx| Tela::nova(cx));
    cx.run_until_parked();
    let comum = Modifiers::default();
    clicar(&tela, MouseButton::Left, comum, 0, cx);
    clicar(&tela, MouseButton::Left, Modifiers::command(), 1, cx);
    for (foto, do_menu) in [(1, vec![0, 1]), (2, vec![2])] {
        clicar(&tela, MouseButton::Right, comum, foto, cx);
        assert_eq!(cx.update(|_, cx| tela.read(cx).do_menu.clone()), do_menu);
    }
}
