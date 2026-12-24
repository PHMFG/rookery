use std::path::PathBuf;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ElementId, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{celula, raio};

use crate::appearance::ComTema;
use crate::control::parte;
use crate::nav_item::AoSoltar;
use crate::nest::{Aceita, Borda, FUNDURA, Ninho, borda_do_ninho, ouvir_arquivos, sair};

#[derive(IntoElement)]
pub struct AreaDeSoltar {
    id: ElementId,
    nome: SharedString,
    conteudo: Vec<AnyElement>,
    aceita: Option<Aceita>,
    ao_soltar: Option<AoSoltar>,
}

impl AreaDeSoltar {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            conteudo: Vec::new(),
            aceita: None,
            ao_soltar: None,
        }
    }

    pub fn aceitar(mut self, aceita: impl Fn(&[PathBuf]) -> bool + 'static) -> Self {
        self.aceita = Some(Rc::new(aceita));
        self
    }

    pub fn ao_soltar(mut self, acao: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.ao_soltar = Some(Box::new(acao));
        self
    }
}

impl ParentElement for AreaDeSoltar {
    fn extend(&mut self, elementos: impl IntoIterator<Item = AnyElement>) {
        self.conteudo.extend(elementos);
    }
}

impl RenderOnce for AreaDeSoltar {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let ninho = Ninho::da(parte(&self.id, "ninho"), janela, cx);
        let borda = Borda {
            raio: raio::PAINEL,
            tracejada: Some(tema.borda.forte),
            fundura: FUNDURA,
            cor: tema.texto_acento,
        };
        let aceita = self.aceita;
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.nome)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .p(px(FUNDURA as f32 * celula::MOVIMENTO))
            .child(borda_do_ninho(&ninho, borda, false))
            .children(self.conteudo)
            .when_some(self.ao_soltar, |area, acao| {
                ouvir_arquivos(area, &ninho, aceita.clone()).on_drop(
                    move |caminhos: &ExternalPaths, janela, cx| {
                        sair(&ninho, cx);
                        let serve = aceita
                            .as_ref()
                            .is_none_or(|aceita| aceita(caminhos.paths()));
                        if serve {
                            acao(caminhos.paths(), janela, cx);
                        }
                    },
                )
            })
    }
}
