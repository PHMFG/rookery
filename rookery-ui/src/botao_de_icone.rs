use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};
use rookery_tokens::{Cor, altura, raio};

use crate::aparencia::{ComTema, tinta};
use crate::botao::AoClicar;
use crate::dica::Dica;
use crate::icone::Icone;
use crate::peca::{Estado, Onde, Peca, Uso};

#[derive(IntoElement)]
pub struct BotaoDeIcone {
    id: ElementId,
    icone: Icone,
    dica: Dica,
    nome: SharedString,
    onde: Onde,
    estado: Option<Estado>,
    uso: Uso,
    ao_clicar: Option<AoClicar>,
}

struct Cores {
    icone: Cor,
    hover: Cor,
    ativo: Cor,
    icone_ativo: Cor,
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

    fn cores(&self, cx: &App) -> Cores {
        let tema = cx.tema();
        match self.onde {
            Onde::Painel => Cores {
                icone: tema.texto.forte,
                hover: tema.fundo.controle,
                ativo: tema.suave,
                icone_ativo: tema.texto_acento,
            },
            Onde::Chassi => Cores {
                icone: tema.chassi.texto,
                hover: tema.chassi.hover,
                ativo: tema.chassi.ativo,
                icone_ativo: tema.texto_acento,
            },
            Onde::Placa => Cores {
                icone: tema.sobre_acento,
                hover: tema.acento_hover,
                ativo: tema.acento_hover,
                icone_ativo: tema.sobre_acento,
            },
        }
    }
}

impl RenderOnce for BotaoDeIcone {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cores = self.cores(cx);
        let livre = self.uso.livre();
        let ativo = self.estado == Some(Estado::Ativo);
        let (icone, cor) = if ativo {
            (self.icone.cheio(), cores.icone_ativo)
        } else {
            (self.icone, cores.icone)
        };
        Peca::nova(self.id, Role::Button, self.nome, raio::CONTROLE)
            .onde(self.onde)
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
            .size(px(altura::CONTROLE))
            .rounded(px(raio::CONTROLE))
            .when(ativo, |peca| peca.bg(tinta(cores.ativo)))
            .child(icone.desenhar(cor))
            .when(livre, |peca| {
                peca.tooltip_show_delay(Dica::espera(cx))
                    .tooltip(self.dica.ao_passar())
                    .when(!ativo, |peca| {
                        peca.hover(|peca| peca.bg(tinta(cores.hover)))
                    })
                    .when_some(self.ao_clicar, |peca, acao| peca.on_click(acao))
            })
    }
}
