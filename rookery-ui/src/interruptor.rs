use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};
use rookery_tokens::{altura, celula, espaco, raio, texto, traco};

use crate::aparencia::{ComTema, com_estilo, glifo, tinta};
use crate::medida;
use crate::peca::{Peca, Uso, com_alvo_minimo};

const LARGURA: f32 = 36.0;
const LADO_DA_CHAVE: f32 = 12.0;
const LADO_DO_GLIFO: f32 = 10.0;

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

fn desenho(chave: Chave, cx: &App) -> Div {
    let tema = cx.tema();
    let (fundo, cor) = match chave {
        Chave::Desligada => (tema.borda.forte, tema.fundo.painel),
        Chave::Ligada => (tema.acento, tema.sobre_acento),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .w(px(LARGURA))
        .h(px(altura::CHIP))
        .p(px(espaco::E4))
        .rounded(px(raio::CONTROLE))
        .bg(tinta(fundo))
        .when(chave == Chave::Ligada, |trilho| trilho.justify_end())
        .child(
            div()
                .size(px(LADO_DA_CHAVE))
                .rounded(px(raio::CELULA))
                .bg(tinta(cor)),
        )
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
        let peca = Peca::nova(self.id, Role::Switch, self.nome, raio::CONTROLE)
            .recuar_anel((medida::ALVO_MINIMO - altura::CHIP) / 2.0)
            .montar(div(), &self.uso, janela, cx)
            .flex_none()
            .child(desenho(self.chave, cx));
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
            .h(px(medida::ALTURA_DO_AJUSTE))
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
            .child(desenho(self.chave, cx));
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

pub(crate) fn caixa_da_marca(marcacao: Marcacao, cx: &App) -> Div {
    let tema = cx.tema();
    let caixa = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(altura::CHIP))
        .rounded(px(raio::CELULA));
    match marcacao {
        Marcacao::Vazia => caixa
            .border(px(traco::FINO))
            .border_color(tinta(tema.borda.forte)),
        Marcacao::Parcial => caixa.bg(tinta(tema.acento)).child(
            div()
                .w(px(LADO_DO_GLIFO))
                .h(px(celula::ICONE))
                .bg(tinta(tema.sobre_acento)),
        ),
        Marcacao::Marcada => caixa
            .bg(tinta(tema.acento))
            .child(glifo(cx).desenhar(LADO_DO_GLIFO, tema.sobre_acento)),
    }
}

impl RenderOnce for MarcaDeSelecao {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let marcacao = self.marcacao;
        let livre = self.uso.livre();
        let peca = Peca::nova(self.id, Role::CheckBox, self.nome, raio::CELULA)
            .recuar_anel((medida::ALVO_MINIMO - altura::CHIP) / 2.0)
            .montar(div(), &self.uso, janela, cx)
            .flex_none()
            .aria_toggled(marcacao.acessivel())
            .child(caixa_da_marca(marcacao, cx))
            .when_some(self.ao_marcar.filter(|_| livre), |peca, acao| {
                peca.on_click(move |_, janela, cx| acao(marcacao.seguinte(), janela, cx))
            });
        com_alvo_minimo(peca, altura::CHIP)
    }
}
