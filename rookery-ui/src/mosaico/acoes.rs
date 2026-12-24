use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, MouseMoveEvent, ParentElement, Pixels, Role, StatefulInteractiveElement, Styled,
    Text, Window, canvas, div,
};

use super::Mosaico;
use super::arranjo::Vista;
use crate::botao_de_icone::BotaoDeIcone;
use crate::cartao::{barra_de_acoes, canto_de_cima, selo};
use crate::disposicao::Lugar;
use crate::movimento::compasso::agora;

pub(super) type Acoes = Rc<dyn Fn(usize, &mut App) -> Vec<BotaoDeIcone>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DonoDaAcao {
    lista: usize,
    indice: usize,
}

struct Destaque {
    dono: DonoDaAcao,
    foto: Bounds<Pixels>,
    nome: String,
    selo: Option<String>,
    acoes: Acoes,
    foco: FocusHandle,
}

impl Mosaico {
    pub fn com_acoes(
        mut self,
        acoes: impl Fn(usize, &mut App) -> Vec<BotaoDeIcone> + 'static,
    ) -> Self {
        self.acoes = Some(Rc::new(acoes));
        self
    }

    pub(super) fn passar_o_mouse(
        &mut self,
        evento: &MouseMoveEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mouse = Some(evento.position);
        if self.oferece_acoes() && self.item_em(evento.position) != self.em_destaque {
            cx.notify();
        }
    }

    pub(super) fn ao_entrar_ou_sair(
        &mut self,
        dentro: &bool,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !dentro && self.mouse.take().is_some() && self.em_destaque.is_some() {
            cx.notify();
        }
    }

    fn oferece_acoes(&self) -> bool {
        self.acoes.is_some() && self.vista != Vista::Lista
    }

    fn comecar_acao(
        &mut self,
        dono: DonoDaAcao,
        clique: &ClickEvent,
        janela: &Window,
        cx: &App,
    ) -> bool {
        let desde_o_primeiro = clique.click_count() < 2 || self.primeiro_clique == Some(dono);
        let pode = dono.lista == self.lista && desde_o_primeiro;
        self.em_acao = pode && self.foco_das_acoes.contains_focused(janela, cx);
        pode
    }

    pub(super) fn destacar(
        &mut self,
        visiveis: &[Lugar],
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let com_foco = self.foco_das_acoes.contains_focused(janela, cx);
        let ultimo = self.foco_da_acao.as_ref();
        let voltou = com_foco || ultimo.is_some_and(|foco| foco.is_focused(janela));
        if com_foco {
            self.foco_da_acao = janela.focused(cx);
        }
        self.em_acao &= !voltou && !self.foco.is_focused(janela);
        let antes = self.em_destaque;
        self.em_destaque = self
            .quem_mostra_acoes(com_foco || self.em_acao, janela, cx)
            .filter(|indice| visiveis.iter().any(|lugar| lugar.indice == *indice));
        let ficou = antes.is_some() && self.em_destaque == antes;
        if voltou && !ficou {
            let foco = self.foco.clone();
            janela.defer(cx, move |janela, cx| foco.focus(janela, cx));
        }
    }

    fn quem_mostra_acoes(&self, em_uso: bool, janela: &Window, cx: &App) -> Option<usize> {
        let quieto = self.mudanca.is_none() && self.despedida.is_none() && self.laco.is_none();
        if !self.oferece_acoes() || !quieto || cx.has_active_drag() {
            return None;
        }
        if janela.last_input_was_keyboard() {
            return if em_uso {
                self.em_destaque
            } else {
                self.em_foco().filter(|_| self.foco.is_focused(janela))
            };
        }
        if self.preparo.rolando(agora(cx)) {
            return None;
        }
        self.item_em(self.mouse?)
    }

    fn destaque(&self) -> Option<Destaque> {
        let indice = self.em_destaque?;
        let visto = self.vistos.iter().find(|visto| visto.indice == indice)?;
        Some(Destaque {
            dono: DonoDaAcao {
                lista: self.lista,
                indice,
            },
            foto: visto.foto,
            nome: self.acervo.nome(indice),
            selo: self.acervo.selo(indice),
            acoes: Rc::clone(self.acoes.as_ref()?),
            foco: self.foco_das_acoes.clone(),
        })
    }
}

fn selo_mudo(dizer: String, cx: &App) -> Div {
    selo(Text::new_inaccessible(dizer.into()), cx)
}

pub(super) fn so_o_selo(dizer: String, chegada: f32, cx: &App) -> AnyElement {
    let selo = selo_mudo(dizer, cx).opacity(chegada);
    div()
        .relative()
        .size_full()
        .child(canto_de_cima(Some(selo.into_any_element()), None))
        .into_any_element()
}

pub(super) fn camada_de_acoes(mosaico: Entity<Mosaico>) -> impl IntoElement {
    canvas(
        move |_, janela, cx| {
            let destaque = mosaico.read(cx).destaque()?;
            let foto = destaque.foto;
            let mut canto = canto_com_acoes(&mosaico, destaque, cx);
            canto.prepaint_as_root(foto.origin, foto.size.map(Into::into), janela, cx);
            Some(canto)
        },
        |_, canto, janela, cx| {
            if let Some(mut canto) = canto {
                canto.paint(janela, cx);
            }
        },
    )
    .absolute()
    .size_full()
}

fn canto_com_acoes(mosaico: &Entity<Mosaico>, destaque: Destaque, cx: &mut App) -> AnyElement {
    let dono = destaque.dono;
    let apertado = mosaico.clone();
    let botoes: Vec<_> = (destaque.acoes)(dono.indice, cx)
        .into_iter()
        .map(|botao| {
            let mosaico = mosaico.clone();
            botao.so_se(move |clique, janela, cx| {
                mosaico.update(cx, |mosaico, cx| {
                    mosaico.comecar_acao(dono, clique, janela, cx)
                })
            })
        })
        .collect();
    let selo = destaque
        .selo
        .map(|dizer| selo_mudo(dizer, cx).into_any_element());
    let acoes = (!botoes.is_empty()).then(|| {
        barra_de_acoes(cx)
            .id(("acoes", dono.indice))
            .role(Role::Group)
            .aria_label(format!("Ações de {}", destaque.nome))
            .track_focus(&destaque.foco)
            .capture_any_mouse_down(move |evento, janela, cx| {
                janela.prevent_default();
                if evento.click_count < 2 {
                    apertado.update(cx, |mosaico, _| mosaico.primeiro_clique = Some(dono));
                }
            })
            .children(botoes)
            .into_any_element()
    });
    div()
        .id(("canto", dono.lista))
        .relative()
        .size_full()
        .child(canto_de_cima(selo, acoes))
        .into_any_element()
}
