use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, InteractiveElement, IntoElement,
    MouseMoveEvent, ParentElement, Pixels, Role, StatefulInteractiveElement, Styled, Text, Window,
    canvas, div,
};

use super::Mosaico;
use super::arranjo::Vista;
use crate::botao_de_icone::BotaoDeIcone;
use crate::cartao::{barra_de_acoes, canto_de_cima, selo};
use crate::disposicao::Lugar;
use crate::movimento::compasso::agora;

pub(super) type Acoes = Rc<dyn Fn(usize, &mut App) -> Vec<BotaoDeIcone>>;

struct Destaque {
    indice: usize,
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
        if self.acoes.is_some() && self.item_em(evento.position) != self.em_destaque {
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

    pub(super) fn destacar(
        &mut self,
        visiveis: &[Lugar],
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let com_foco = self.foco_das_acoes.contains_focused(janela, cx);
        let antes = self.em_destaque;
        self.em_destaque = self
            .quem_mostra_acoes(com_foco, janela, cx)
            .filter(|indice| visiveis.iter().any(|lugar| lugar.indice == *indice));
        let ficou = antes.is_some() && self.em_destaque == antes;
        if com_foco && !ficou {
            let foco = self.foco.clone();
            janela.defer(cx, move |janela, cx| foco.focus(janela, cx));
        }
    }

    fn quem_mostra_acoes(&self, com_foco: bool, janela: &Window, cx: &App) -> Option<usize> {
        let quieto = self.mudanca.is_none() && self.despedida.is_none() && self.laco.is_none();
        let oferece = self.acoes.is_some() && self.vista != Vista::Lista;
        if !oferece || !quieto || cx.has_active_drag() {
            return None;
        }
        if janela.last_input_was_keyboard() {
            return if com_foco {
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
            indice,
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
            let mut canto = canto_com_acoes(destaque, cx);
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

fn canto_com_acoes(destaque: Destaque, cx: &mut App) -> AnyElement {
    let botoes = (destaque.acoes)(destaque.indice, cx);
    let selo = destaque
        .selo
        .map(|dizer| selo_mudo(dizer, cx).into_any_element());
    let acoes = (!botoes.is_empty()).then(|| {
        barra_de_acoes(cx)
            .id(("acoes", destaque.indice))
            .role(Role::Group)
            .aria_label(format!("Ações de {}", destaque.nome))
            .track_focus(&destaque.foco)
            .capture_any_mouse_down(|_, janela, _| janela.prevent_default())
            .children(botoes)
            .into_any_element()
    });
    div()
        .relative()
        .size_full()
        .child(canto_de_cima(selo, acoes))
        .into_any_element()
}
