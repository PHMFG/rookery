use gpui::prelude::FluentBuilder;
use gpui::{
    App, AppContext, Context, Div, Entity, ExternalDragPayload, FileDragPaths, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point,
    ScrollEvent, Stateful, StatefulInteractiveElement, Window, px,
};
use rookery_tokens::{duration, space};

use super::arrangement::MARGEM;
use super::marquee::Laco;
use super::stack::{CARTOES_NA_PILHA, CartaoArrastado, Pilha};
use super::{COLUNA_MAXIMA, COLUNA_MINIMA, EventoDoMosaico, ItensArrastados, Mosaico, Visto};
use crate::editor::EscolherTudo;
use crate::keyboard::Fechar;
use crate::motion::clock::{agora, no_proximo_quadro, parado};
use crate::motion::playback::Marcha;
use crate::selection::{Escolha, Selecao};
use crate::tile_layout::Direcao;

const LINHA_DA_RODA: f32 = 40.0;
const CONTEUDO_DA_PAGINA: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AoSoltar {
    Nada,
    EscolherSo(usize),
    Tirar(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Apertado {
    indice: usize,
    ao_soltar: AoSoltar,
}

impl Mosaico {
    pub(super) fn pousar_em(
        &mut self,
        indice: usize,
        cx: &mut Context<Self>,
        mudar: impl FnOnce(&mut Escolha),
    ) {
        let ja_estava = self.selecao().contem(indice);
        self.escolher(cx, mudar);
        if !ja_estava && !parado(cx) {
            self.pousos
                .insert(indice, Marcha::nova(duration::SWAP, agora(cx)));
        }
    }

    pub(super) fn item_em(&self, ponto: Point<Pixels>) -> Option<usize> {
        if self.mudanca.is_some() || self.despedida.is_some() {
            return self
                .vistos
                .iter()
                .find(|visto| visto.item.contains(&ponto))
                .map(|visto| visto.indice);
        }
        let disposicao = &self.arranjo.as_ref()?.disposicao;
        let dentro = ponto - self.canto;
        let x = f32::from(dentro.x) - space::S12;
        let y = f64::from(f32::from(dentro.y)) - MARGEM + self.rolagem;
        disposicao.no_ponto(x, y).map(|lugar| lugar.indice)
    }

    pub(super) fn apertar(
        &mut self,
        evento: &MouseDownEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let teclas = evento.modifiers;
        let Some(indice) = self.item_em(evento.position) else {
            if !teclas.platform && !teclas.shift {
                self.trocar_selecao(Selecao::nenhuma(), cx);
            }
            let antes = self.selecao().clone();
            self.laco = Some(Laco::novo(evento.position, self.canto, self.rolagem, antes));
            return;
        };
        if evento.click_count == 2 {
            if self.primeiro_clique.is_none() {
                cx.emit(EventoDoMosaico::Abriu(indice));
            }
            return;
        }
        self.primeiro_clique = None;
        let escolhido = self.selecao().contem(indice);
        let ao_soltar = match (teclas.shift, teclas.platform, escolhido) {
            (true, _, _) => {
                self.escolher(cx, |escolha| escolha.estender_ate(indice));
                AoSoltar::Nada
            }
            (false, true, true) => AoSoltar::Tirar(indice),
            (false, true, false) => {
                self.pousar_em(indice, cx, |escolha| escolha.somar(indice));
                AoSoltar::Nada
            }
            (false, false, true) => AoSoltar::EscolherSo(indice),
            (false, false, false) => {
                self.pousar_em(indice, cx, |escolha| escolha.so(indice));
                AoSoltar::Nada
            }
        };
        self.apertado = Some(Apertado { indice, ao_soltar });
        cx.notify();
    }

    pub(super) fn soltar(
        &mut self,
        _: &MouseUpEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.laco.take().is_some() {
            cx.notify();
        }
        match self.apertado.take().map(|apertado| apertado.ao_soltar) {
            Some(AoSoltar::EscolherSo(indice)) => {
                self.escolher(cx, |escolha| escolha.so(indice));
            }
            Some(AoSoltar::Tirar(indice)) => self.escolher(cx, |escolha| escolha.tirar(indice)),
            Some(AoSoltar::Nada) => cx.notify(),
            None => {}
        }
    }

    pub(super) fn pedir_menu(
        &mut self,
        evento: &MouseDownEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(indice) = self.item_em(evento.position) else {
            return;
        };
        if !self.selecao().contem(indice) {
            self.escolher(cx, |escolha| escolha.so(indice));
        }
        cx.emit(EventoDoMosaico::PediuMenu(evento.position));
    }

    pub(super) fn teclar(
        &mut self,
        evento: &KeyDownEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let teclas = &evento.keystroke;
        if teclas.modifiers.platform || teclas.modifiers.control || teclas.modifiers.alt {
            return;
        }
        let ultimo = self.acervo.total().checked_sub(1);
        let destino = match teclas.key.as_str() {
            "up" => self.ao_lado(Direcao::Acima),
            "down" => self.ao_lado(Direcao::Abaixo),
            "left" => self.ao_lado(Direcao::Esquerda),
            "right" => self.ao_lado(Direcao::Direita),
            "home" => ultimo.map(|_| 0),
            "end" => ultimo,
            "pagedown" => return self.virar_pagina(1.0, cx),
            "pageup" => return self.virar_pagina(-1.0, cx),
            "enter" => return self.emitir_do_foco(EventoDoMosaico::Abriu, cx),
            "space" => return self.emitir_do_foco(EventoDoMosaico::PediuPrevia, cx),
            _ => return,
        };
        cx.stop_propagation();
        let Some(destino) = destino else {
            return;
        };
        if teclas.modifiers.shift {
            self.escolher(cx, |escolha| escolha.estender_ate(destino));
        } else {
            self.pousar_em(destino, cx, |escolha| escolha.so(destino));
        }
        self.revelar(destino, cx);
    }

    fn ao_lado(&self, direcao: Direcao) -> Option<usize> {
        let Some(atual) = self.escolha.em_foco() else {
            return self.primeiro_visivel;
        };
        self.arranjo.as_ref()?.disposicao.vizinho(atual, direcao)
    }

    fn virar_pagina(&mut self, sentido: f64, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let passo = self.altura_da_janela * CONTEUDO_DA_PAGINA * sentido;
        self.rolar_ate(self.rolagem + passo, cx);
    }

    pub(super) fn beliscar(
        &mut self,
        evento: &PinchEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let nova = self.coluna_minima * (1.0 + evento.delta);
        if nova.clamp(COLUNA_MINIMA, COLUNA_MAXIMA) != self.coluna_minima {
            self.trocar_coluna(nova, cx);
        }
    }

    fn emitir_do_foco(&mut self, evento: fn(usize) -> EventoDoMosaico, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some(indice) = self.em_foco() {
            if !self.selecao().contem(indice) {
                self.escolher(cx, |escolha| escolha.so(indice));
            }
            cx.emit(evento(indice));
        }
    }

    pub(super) fn escolher_tudo(
        &mut self,
        _: &EscolherTudo,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.trocar_selecao(Selecao::da_faixa(0..self.acervo.total()), cx);
    }

    pub(super) fn ao_fechar(&mut self, _: &Fechar, _janela: &mut Window, cx: &mut Context<Self>) {
        if self.selecao().vazia() {
            cx.propagate();
        } else {
            self.trocar_selecao(Selecao::nenhuma(), cx);
        }
    }

    pub(super) fn rodar(
        &mut self,
        evento: &ScrollEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let passo = evento.delta.pixel_delta(px(LINHA_DA_RODA)).y;
        self.rolar_ate(self.rolagem - f64::from(f32::from(passo)), cx);
    }

    pub(super) fn seguir_laco(&mut self, janela: &Window, cx: &mut Context<Self>) {
        let Some(laco) = &self.laco else {
            return;
        };
        let passo = laco.passo_na_borda(self.area);
        if passo != 0.0 {
            self.rolar_ate(self.rolagem + passo, cx);
            self.escolher_no_laco(cx);
            no_proximo_quadro(janela);
        }
    }

    fn arrastar_laco(&mut self, ponto: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(laco) = &mut self.laco {
            laco.ponto = ponto;
            self.escolher_no_laco(cx);
        }
    }

    fn escolher_no_laco(&mut self, cx: &mut Context<Self>) {
        let (Some(laco), Some(arranjo)) = (&self.laco, &self.arranjo) else {
            return;
        };
        let escolhidos = laco.escolhidos(&arranjo.disposicao, self.canto, self.rolagem);
        self.trocar_selecao(escolhidos, cx);
    }

    pub(super) fn com_arrasto(&self, area: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let area = lembrar_onde_apertou(area);
        if self.apertado.is_none() || self.selecao().vazia() {
            return area;
        }
        let mosaico = cx.entity();
        area.on_drag(
            ItensArrastados(self.selecao().clone()),
            move |itens, _, _, cx| {
                let quantos = itens.0.quantos();
                let pilha = mosaico.update(cx, |mosaico, cx| {
                    let pilha = mosaico.empilhar(quantos, cx);
                    mosaico.apertado = None;
                    pilha
                });
                cx.new(|_| pilha)
            },
        )
        .when_some(self.caminhos.clone(), |area, caminhos| {
            area.external_drag_payload(move |itens: &ItensArrastados, _, cx| {
                let arquivos = caminhos(&itens.0, cx)
                    .into_iter()
                    .map(|caminho| (caminho, false));
                Some(ExternalDragPayload::Files(FileDragPaths::new(arquivos)))
            })
        })
    }

    fn empilhar(&self, quantos: usize, cx: &mut App) -> Pilha {
        let apertado = self.apertado.map(|apertado| apertado.indice);
        let escolhidos = self
            .vistos
            .iter()
            .filter(|visto| self.selecao().contem(visto.indice));
        let mut vistos: Vec<&Visto> = escolhidos.collect();
        vistos.sort_by_key(|visto| Some(visto.indice) != apertado);
        let cartoes = vistos
            .into_iter()
            .take(CARTOES_NA_PILHA)
            .map(|visto| CartaoArrastado {
                foto: visto.foto,
                cor: self.acervo.quadro(visto.indice).cor,
                imagem: self.pronta(visto.indice),
            })
            .collect();
        Pilha {
            cartoes,
            quantos: format!("{quantos} itens").into(),
            desde: (quantos > 1 && !parado(cx)).then(|| agora(cx)),
        }
    }
}

fn lembrar_onde_apertou(area: Stateful<Div>) -> Stateful<Div> {
    area.on_aux_click(|_, _, _| {})
}

pub(super) fn ouvir_laco(mosaico: &Entity<Mosaico>, janela: &mut Window, cx: &App) {
    if mosaico.read(cx).laco.is_none() {
        return;
    }
    let mosaico = mosaico.clone();
    janela.on_mouse_event(move |evento: &MouseMoveEvent, fase, _, cx| {
        if fase.bubble() && evento.pressed_button == Some(MouseButton::Left) {
            mosaico.update(cx, |mosaico, cx| mosaico.arrastar_laco(evento.position, cx));
        }
    });
}
