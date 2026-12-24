use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::{Peca, Uso, parte};
use crate::icon::Icone;
use crate::icon_button::BotaoDeIcone;
use crate::popup_menu::{ComMenu, Entrada, ItemDeMenu, Menu};

const NIVEIS_A_MOSTRA: usize = 3;
const NOME_DO_MENU: &str = "Níveis do meio";

type Ida = Rc<dyn Fn(&mut Window, &mut App)>;

struct Nivel {
    nome: SharedString,
    ir: Ida,
}

#[derive(IntoElement)]
pub struct Trilha {
    id: ElementId,
    anteriores: Vec<Nivel>,
    atual: SharedString,
}

impl Trilha {
    pub fn nova(id: impl Into<ElementId>, atual: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            anteriores: Vec::new(),
            atual: atual.into(),
        }
    }

    pub fn anterior(
        mut self,
        nome: impl Into<SharedString>,
        ir: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.anteriores.push(Nivel {
            nome: nome.into(),
            ir: Rc::new(ir),
        });
        self
    }

    fn separar_os_do_meio(&mut self) -> Vec<Nivel> {
        if self.anteriores.len() < NIVEIS_A_MOSTRA {
            Vec::new()
        } else {
            self.anteriores.split_off(1)
        }
    }
}

fn anterior(indice: usize, nivel: Nivel, janela: &mut Window, cx: &mut App) -> AnyElement {
    let tema = cx.tema();
    let ir = nivel.ir;
    Peca::nova(
        ("nivel", indice),
        Role::Link,
        nivel.nome.clone(),
        radius::CONTROL,
    )
    .montar(
        com_estilo(div(), text::BODY_MEDIUM),
        &Uso::Livre,
        janela,
        cx,
    )
    .flex()
    .items_center()
    .h(px(height::CONTROL))
    .px(px(space::S4))
    .rounded(px(radius::CONTROL))
    .text_color(tinta(tema.text.medium))
    .whitespace_nowrap()
    .hover(|peca| peca.bg(tinta(tema.background.control)))
    .child(nivel.nome)
    .on_click(move |_, janela, cx| ir(janela, cx))
    .into_any_element()
}

fn do_meio(id: &ElementId, niveis: Vec<Nivel>, janela: &mut Window, cx: &mut App) -> AnyElement {
    let menu = janela.use_keyed_state(parte(id, "menu"), cx, |_, cx| {
        Menu::novo(NOME_DO_MENU, [], cx)
    });
    let entradas = niveis.into_iter().map(|nivel| {
        let ir = nivel.ir;
        Entrada::from(ItemDeMenu::novo(nivel.nome).ao_escolher(move |janela, cx| ir(janela, cx)))
    });
    menu.update(cx, |menu, _| menu.repor(entradas));
    let gatilho = BotaoDeIcone::novo("niveis-do-meio", Icone::Opcoes, NOME_DO_MENU)
        .ao_clicar(Menu::alternador(&menu));
    ComMenu::novo(gatilho, &menu).into_any_element()
}

impl RenderOnce for Trilha {
    fn render(mut self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let escondidos = self.separar_os_do_meio();
        let mut niveis: Vec<AnyElement> = self
            .anteriores
            .into_iter()
            .enumerate()
            .map(|(indice, nivel)| anterior(indice, nivel, janela, cx))
            .collect();
        if !escondidos.is_empty() {
            niveis.push(do_meio(&self.id, escondidos, janela, cx));
        }
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label("Caminho")
            .flex()
            .items_center()
            .min_w_0()
            .children(niveis.into_iter().flat_map(|nivel| {
                let seta = Icone::Direita.desenhar(tema.text.weak);
                [nivel, seta.into_any_element()]
            }))
            .child(
                com_estilo(div(), text::LABEL_MEDIUM)
                    .id("atual")
                    .role(Role::Label)
                    .aria_label(self.atual.clone())
                    .min_w_0()
                    .px(px(space::S4))
                    .truncate()
                    .text_color(tinta(tema.text.strong))
                    .child(self.atual),
            )
    }
}
