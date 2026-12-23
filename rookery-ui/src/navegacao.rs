use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::botao::AoClicar;
use crate::icone::Icone;
use crate::medida;
use crate::mosaico::ItensArrastados;
use crate::movimento::compasso::agora;
use crate::movimento::fundo::Tons;
use crate::ninho::{Borda, Ninho, borda_do_ninho, ouvir_arquivos, ouvir_itens, sair};
use crate::palco::{Pouso, acender, marcar_lugar, pouso_em};
use crate::peca::{Estado, Onde, Peca, Uso, parte};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NivelDaBarra {
    #[default]
    Primeiro,
    Segundo,
}

type AoReceber = Box<dyn Fn(&ItensArrastados, &mut Window, &mut App)>;
pub(crate) type AoSoltar = Box<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ItemDeNavegacao {
    id: ElementId,
    nome: SharedString,
    icone: Icone,
    contagem: Option<SharedString>,
    nivel: NivelDaBarra,
    estado: Estado,
    ao_clicar: Option<AoClicar>,
    ao_soltar: Option<AoSoltar>,
    ao_receber: Option<AoReceber>,
}

impl ItemDeNavegacao {
    pub fn novo(id: impl Into<ElementId>, icone: Icone, nome: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            icone,
            contagem: None,
            nivel: NivelDaBarra::Primeiro,
            estado: Estado::Comum,
            ao_clicar: None,
            ao_soltar: None,
            ao_receber: None,
        }
    }

    pub fn contagem(mut self, contagem: impl Into<SharedString>) -> Self {
        self.contagem = Some(contagem.into());
        self
    }

    pub fn nivel(mut self, nivel: NivelDaBarra) -> Self {
        self.nivel = nivel;
        self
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

    pub fn ao_soltar(mut self, acao: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.ao_soltar = Some(Box::new(acao));
        self
    }

    pub fn ao_receber(
        mut self,
        acao: impl Fn(&ItensArrastados, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_receber = Some(Box::new(acao));
        self
    }
}

fn contagem_a_mostra(
    id: &ElementId,
    nova: Option<SharedString>,
    pouso: Pouso,
    janela: &mut Window,
    cx: &mut App,
) -> Option<SharedString> {
    let guardada = janela.use_keyed_state(parte(id, "contagem"), cx, |_, _| nova.clone());
    if pouso != Pouso::AindaNoAr && *guardada.read(cx) != nova {
        guardada.update(cx, |guardada, _| *guardada = nova);
    }
    guardada.read(cx).clone()
}

impl RenderOnce for ItemDeNavegacao {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let ativo = self.estado == Estado::Ativo;
        let (estilo, cor, cor_do_icone, cor_da_contagem, icone) = if ativo {
            (
                texto::ROTULO_MEDIO,
                tema.texto.forte,
                tema.texto_acento,
                tema.chassi.ativo_contagem,
                self.icone.cheio(),
            )
        } else {
            (
                texto::CORPO_MEDIO,
                tema.chassi.texto,
                tema.chassi.texto,
                tema.chassi.texto_medio,
                self.icone,
            )
        };
        let recuo = match self.nivel {
            NivelDaBarra::Primeiro => espaco::E4,
            NivelDaBarra::Segundo => medida::RECUO_DO_SEGUNDO_NIVEL,
        };
        let tons = if ativo {
            Tons {
                repouso: Some(tema.chassi.ativo),
                hover: None,
                bicada: Some(tema.fundo.controle_hover),
            }
        } else {
            Tons {
                repouso: None,
                hover: Some(tema.chassi.hover),
                bicada: Some(tema.chassi.fundo),
            }
        };
        let ninho = Ninho::da(parte(&self.id, "ninho"), janela, cx);
        let pouso = pouso_em(&self.id, janela, cx);
        let contagem = contagem_a_mostra(&self.id, self.contagem, pouso, janela, cx);
        let (lugar, pasta) = (marcar_lugar(self.id.clone()), self.id.clone());
        let borda = Borda {
            raio: raio::CONTROLE,
            tracejada: None,
            fundura: 1,
            cor: if ativo {
                tema.texto_acento
            } else {
                tema.chassi.texto
            },
        };
        Peca::nova(self.id, Role::Button, self.nome.clone(), raio::CONTROLE)
            .onde(if ativo { Onde::Painel } else { Onde::Chassi })
            .tons(tons)
            .montar(com_estilo(div(), estilo), &Uso::Livre, janela, cx)
            .aria_selected(ativo)
            .when_some(contagem.clone(), |peca, contagem| peca.aria_value(contagem))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(espaco::E4))
            .w_full()
            .h(px(altura::CONTROLE))
            .pl(px(recuo))
            .pr(px(espaco::E8))
            .rounded(px(raio::CONTROLE))
            .text_color(tinta(cor))
            .child(lugar)
            .child(borda_do_ninho(&ninho, borda, pouso == Pouso::Aceso))
            .child(icone.desenhar(cor_do_icone))
            .child(div().flex_1().min_w_0().truncate().child(self.nome))
            .children(contagem.map(|contagem| {
                com_estilo(div(), texto::ROTULO_PEQUENO)
                    .flex_none()
                    .text_color(tinta(cor_da_contagem))
                    .child(contagem)
            }))
            .when_some(self.ao_clicar, |peca, acao| peca.on_click(acao))
            .when_some(self.ao_receber, |peca, acao| {
                let ao_largar = ninho.clone();
                ouvir_itens(peca, &ninho).on_drop(move |itens: &ItensArrastados, janela, cx| {
                    sair(&ao_largar, cx);
                    acender(pasta.clone(), agora(cx), janela, cx);
                    acao(itens, janela, cx);
                })
            })
            .when_some(self.ao_soltar, |peca, acao| {
                ouvir_arquivos(peca, &ninho, None).on_drop(
                    move |caminhos: &ExternalPaths, janela, cx| {
                        sair(&ninho, cx);
                        acao(caminhos.paths(), janela, cx);
                    },
                )
            })
    }
}
