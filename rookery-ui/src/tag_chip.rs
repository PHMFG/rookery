use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Toggled,
    Window, div, px,
};
use rookery_tokens::{Color, height, radius, space, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::button::AoClicar;
use crate::control::{Estado, Peca, Uso};
use crate::icon::Icone;
use crate::motion::background::Tons;
use crate::size;

type AoRemover = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Etiqueta {
    id: ElementId,
    nome: SharedString,
    estado: Estado,
    ao_clicar: Option<AoClicar>,
    ao_remover: Option<AoRemover>,
}

struct Cores {
    fundo: Color,
    hover: Color,
    texto: Color,
}

impl Etiqueta {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            estado: Estado::Comum,
            ao_clicar: None,
            ao_remover: None,
        }
    }

    pub fn estado(mut self, estado: Estado) -> Self {
        self.estado = estado;
        self
    }

    pub fn ao_clicar(
        mut self,
        acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_clicar = Some(Box::new(acao));
        self
    }

    pub fn ao_remover(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.ao_remover = Some(Rc::new(acao));
        self
    }

    fn cores(&self, cx: &App) -> Cores {
        let tema = cx.tema();
        match (self.estado, &self.ao_remover) {
            (Estado::Ativo, _) => Cores {
                fundo: tema.accent,
                hover: tema.accent_hover,
                texto: tema.on_accent,
            },
            (Estado::Comum, Some(_)) => Cores {
                fundo: tema.soft,
                hover: tema.soft,
                texto: tema.accent_text,
            },
            (Estado::Comum, None) => Cores {
                fundo: tema.background.control,
                hover: tema.background.control_hover,
                texto: tema.text.strong,
            },
        }
    }
}

impl RenderOnce for Etiqueta {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cores = self.cores(cx);
        let respiro_da_direita = match self.ao_remover {
            Some(_) => space::S2,
            None => space::S8,
        };
        let base = com_estilo(div(), text::LABEL_SMALL)
            .flex()
            .flex_none()
            .items_center()
            .h(px(height::CHIP))
            .pl(px(space::S8))
            .pr(px(respiro_da_direita))
            .gap(px(space::S2))
            .rounded(px(radius::CELL))
            .text_color(tinta(cores.texto))
            .whitespace_nowrap();
        let nome = self.nome.clone();
        let fechar = self.ao_remover.clone().map(|remover| {
            Peca::nova(
                "fechar",
                Role::Button,
                format!("Tirar {}", self.nome),
                radius::CELL,
            )
            .montar(div(), &Uso::Livre, janela, cx)
            .flex_none()
            .p(px((size::ALVO_MINIMO - size::ICONE_PEQUENO) / 2.0))
            .m(px((size::ICONE_PEQUENO - size::ALVO_MINIMO) / 2.0))
            .child(Icone::FecharPequeno.no_tamanho(size::ICONE_PEQUENO, cores.texto))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, janela, cx| remover(janela, cx))
        });
        let Some(acao) = self.ao_clicar else {
            return base
                .id(self.id)
                .role(Role::Label)
                .aria_label(self.nome)
                .bg(tinta(cores.fundo))
                .child(nome)
                .children(fechar)
                .into_any_element();
        };
        let estado = self.estado;
        Peca::nova(self.id, Role::Button, self.nome, radius::CELL)
            .tons(Tons {
                bicada: Some(cores.fundo),
                ..Tons::default()
            })
            .montar(base, &Uso::Livre, janela, cx)
            .aria_toggled(match estado {
                Estado::Ativo => Toggled::True,
                Estado::Comum => Toggled::False,
            })
            .bg(tinta(cores.fundo))
            .hover(|peca| peca.bg(tinta(cores.hover)))
            .on_click(acao)
            .when_some(self.ao_remover, |peca, remover| {
                peca.on_key_down(move |evento: &KeyDownEvent, janela, cx| {
                    if matches!(evento.keystroke.key.as_str(), "backspace" | "delete") {
                        remover(janela, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .child(nome)
            .children(fechar)
            .into_any_element()
    }
}
