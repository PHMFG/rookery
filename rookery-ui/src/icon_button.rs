use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};
use rookery_tokens::{Color, height, radius};

use crate::appearance::ComTema;
use crate::button::AoClicar;
use crate::control::{Estado, Onde, Peca, Uso, parte};
use crate::icon::Icone;
use crate::motion::background::Tons;
use crate::sparkle::Brilho;
use crate::tooltip::Dica;

#[derive(IntoElement)]
pub struct BotaoDeIcone {
    id: ElementId,
    icone: Icone,
    dica: Dica,
    nome: SharedString,
    onde: Onde,
    estado: Option<Estado>,
    ao_ativar: AoAtivar,
    uso: Uso,
    ao_clicar: Option<AoClicar>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AoAtivar {
    Trocar,
    Brilhar,
}

struct Cores {
    icone: Color,
    hover: Color,
    ativo: Color,
    icone_ativo: Color,
}

impl BotaoDeIcone {
    pub fn novo(id: impl Into<ElementId>, icone: Icone, nome: impl Into<SharedString>) -> Self {
        let nome = nome.into();
        Self {
            id: id.into(),
            icone,
            dica: Dica::nova(nome.clone()),
            nome,
            onde: Onde::Painel,
            estado: None,
            ao_ativar: AoAtivar::Trocar,
            uso: Uso::Livre,
            ao_clicar: None,
        }
    }

    pub fn onde(mut self, onde: Onde) -> Self {
        self.onde = onde;
        self
    }

    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self {
        self.dica = self.dica.atalho(atalho);
        self
    }

    pub fn estado(mut self, estado: Estado) -> Self {
        self.estado = Some(estado);
        self
    }

    pub fn brilhar(mut self) -> Self {
        self.ao_ativar = AoAtivar::Brilhar;
        self
    }

    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_clicar(
        mut self,
        acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_clicar = Some(Box::new(acao));
        self
    }

    pub(crate) fn so_se(
        mut self,
        pode: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.ao_clicar = self.ao_clicar.take().map(|acao| -> AoClicar {
            Box::new(move |clique, janela, cx| {
                if pode(clique, janela, cx) {
                    acao(clique, janela, cx);
                }
            })
        });
        self
    }

    fn cores(&self, cx: &App) -> Cores {
        let tema = cx.tema();
        match self.onde {
            Onde::Painel => Cores {
                icone: tema.text.strong,
                hover: tema.background.control,
                ativo: tema.soft,
                icone_ativo: tema.accent_text,
            },
            Onde::Chassi => Cores {
                icone: tema.chrome.text,
                hover: tema.chrome.hover,
                ativo: tema.chrome.active,
                icone_ativo: tema.accent_text,
            },
            Onde::Placa => Cores {
                icone: tema.on_accent,
                hover: tema.accent_hover,
                ativo: tema.accent_hover,
                icone_ativo: tema.on_accent,
            },
        }
    }
}

impl RenderOnce for BotaoDeIcone {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cores = self.cores(cx);
        let livre = self.uso.livre();
        let ativo = self.estado == Some(Estado::Ativo);
        let brilho = (self.ao_ativar == AoAtivar::Brilhar).then(|| {
            let estado = self.estado.unwrap_or_default();
            Brilho::em(parte(&self.id, "brilho"), estado, janela, cx)
        });
        let cheio = brilho.map_or(ativo, |brilho| brilho.cheia);
        let (icone, cor) = if cheio {
            (self.icone.cheio(), cores.icone_ativo)
        } else {
            (self.icone, cores.icone)
        };
        let tema = cx.tema();
        let tons = if ativo {
            Tons {
                repouso: Some(cores.ativo),
                hover: None,
                bicada: Some(cores.hover),
            }
        } else {
            Tons {
                repouso: None,
                hover: Some(cores.hover),
                bicada: Some(cores.ativo),
            }
        };
        Peca::nova(self.id, Role::Button, self.nome, radius::CONTROL)
            .onde(self.onde)
            .tons(tons)
            .montar(div(), &self.uso, janela, cx)
            .when_some(self.estado, |peca, estado| {
                peca.aria_toggled(match estado {
                    Estado::Ativo => Toggled::True,
                    Estado::Comum => Toggled::False,
                })
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(height::CONTROL))
            .rounded(px(radius::CONTROL))
            .child(icone.desenhar(cor))
            .children(
                brilho.and_then(|brilho| brilho.fagulhas(tema.background.inverse, tema.accent)),
            )
            .when(livre, |peca| {
                peca.tooltip_show_delay(Dica::espera(cx))
                    .tooltip(self.dica.ao_passar())
                    .when_some(self.ao_clicar, |peca, acao| peca.on_click(acao))
            })
    }
}
