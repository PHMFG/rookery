use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::card_frame::Caixa;
use crate::control::{Peca, Uso, com_alvo_minimo, parte};
use crate::size;
use crate::switch_track::Trilho;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chave {
    Desligada,
    Ligada,
}

impl Chave {
    pub fn outra(self) -> Self {
        match self {
            Self::Desligada => Self::Ligada,
            Self::Ligada => Self::Desligada,
        }
    }

    fn acessivel(self) -> Toggled {
        match self {
            Self::Desligada => Toggled::False,
            Self::Ligada => Toggled::True,
        }
    }
}

type AoTrocar = Box<dyn Fn(Chave, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Interruptor {
    id: ElementId,
    nome: SharedString,
    chave: Chave,
    uso: Uso,
    ao_trocar: Option<AoTrocar>,
}

impl Interruptor {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, chave: Chave) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            chave,
            uso: Uso::Livre,
            ao_trocar: None,
        }
    }

    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_trocar(mut self, acao: impl Fn(Chave, &mut Window, &mut App) + 'static) -> Self {
        self.ao_trocar = Some(Box::new(acao));
        self
    }
}

fn com_troca(
    peca: Stateful<Div>,
    chave: Chave,
    uso: &Uso,
    ao_trocar: Option<AoTrocar>,
) -> Stateful<Div> {
    peca.aria_toggled(chave.acessivel())
        .when_some(ao_trocar.filter(|_| uso.livre()), |peca, acao| {
            peca.on_click(move |_, janela, cx| acao(chave.outra(), janela, cx))
        })
}

impl RenderOnce for Interruptor {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let trilho = Trilho::novo(parte(&self.id, "trilho"), self.chave);
        let peca = Peca::nova(self.id, Role::Switch, self.nome, raio::CONTROLE)
            .recuar_anel((size::ALVO_MINIMO - altura::CHIP) / 2.0)
            .montar(div(), &self.uso, janela, cx)
            .flex_none()
            .child(trilho);
        com_troca(
            com_alvo_minimo(peca, altura::CHIP),
            self.chave,
            &self.uso,
            self.ao_trocar,
        )
    }
}

#[derive(IntoElement)]
pub struct LinhaDeAjuste {
    id: ElementId,
    rotulo: SharedString,
    ajuda: Option<SharedString>,
    chave: Chave,
    uso: Uso,
    ao_trocar: Option<AoTrocar>,
}

impl LinhaDeAjuste {
    pub fn nova(id: impl Into<ElementId>, rotulo: impl Into<SharedString>, chave: Chave) -> Self {
        Self {
            id: id.into(),
            rotulo: rotulo.into(),
            ajuda: None,
            chave,
            uso: Uso::Livre,
            ao_trocar: None,
        }
    }

    pub fn ajuda(mut self, ajuda: impl Into<SharedString>) -> Self {
        self.ajuda = Some(ajuda.into());
        self
    }

    pub fn desativada(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_trocar(mut self, acao: impl Fn(Chave, &mut Window, &mut App) + 'static) -> Self {
        self.ao_trocar = Some(Box::new(acao));
        self
    }
}

impl RenderOnce for LinhaDeAjuste {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let trilho = Trilho::novo(parte(&self.id, "trilho"), self.chave);
        let peca = Peca::nova(self.id, Role::Switch, self.rotulo.clone(), raio::CONTROLE)
            .montar(div(), &self.uso, janela, cx)
            .when_some(self.ajuda.clone(), |peca, ajuda| {
                peca.aria_description(ajuda)
            })
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(espaco::E16))
            .h(px(size::ALTURA_DO_AJUSTE))
            .rounded(px(raio::CONTROLE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        com_estilo(div(), texto::CORPO_MEDIO)
                            .truncate()
                            .text_color(tinta(tema.texto.forte))
                            .child(self.rotulo),
                    )
                    .children(self.ajuda.map(|ajuda| {
                        com_estilo(div(), texto::ROTULO_PEQUENO)
                            .truncate()
                            .text_color(tinta(tema.texto.fraco))
                            .child(ajuda)
                    })),
            )
            .child(trilho);
        com_troca(peca, self.chave, &self.uso, self.ao_trocar)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marcacao {
    Vazia,
    Parcial,
    Marcada,
}

impl Marcacao {
    pub fn seguinte(self) -> Self {
        match self {
            Self::Vazia | Self::Parcial => Self::Marcada,
            Self::Marcada => Self::Vazia,
        }
    }

    fn acessivel(self) -> Toggled {
        match self {
            Self::Vazia => Toggled::False,
            Self::Parcial => Toggled::Mixed,
            Self::Marcada => Toggled::True,
        }
    }
}

type AoMarcar = Box<dyn Fn(Marcacao, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct MarcaDeSelecao {
    id: ElementId,
    nome: SharedString,
    marcacao: Marcacao,
    uso: Uso,
    ao_marcar: Option<AoMarcar>,
}

impl MarcaDeSelecao {
    pub fn nova(
        id: impl Into<ElementId>,
        nome: impl Into<SharedString>,
        marcacao: Marcacao,
    ) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            marcacao,
            uso: Uso::Livre,
            ao_marcar: None,
        }
    }

    pub fn desativada(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_marcar(mut self, acao: impl Fn(Marcacao, &mut Window, &mut App) + 'static) -> Self {
        self.ao_marcar = Some(Box::new(acao));
        self
    }
}

impl RenderOnce for MarcaDeSelecao {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let marcacao = self.marcacao;
        let livre = self.uso.livre();
        let caixa = Caixa::nova(parte(&self.id, "caixa"), marcacao);
        let peca = Peca::nova(self.id, Role::CheckBox, self.nome, raio::CELULA)
            .recuar_anel((size::ALVO_MINIMO - altura::CHIP) / 2.0)
            .montar(div(), &self.uso, janela, cx)
            .flex_none()
            .aria_toggled(marcacao.acessivel())
            .child(caixa)
            .when_some(self.ao_marcar.filter(|_| livre), |peca, acao| {
                peca.on_click(move |_, janela, cx| acao(marcacao.seguinte(), janela, cx))
            });
        com_alvo_minimo(peca, altura::CHIP)
    }
}
