use gpui::prelude::FluentBuilder;
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::{Estado, Peca, Uso};
use crate::icon::Icone;
use crate::keyboard::{Fechar, Sentido, vizinho};
use crate::layer::{Camada, Posicao, suspender};
use crate::motion::background::Tons;
use crate::motion::clock::agora;
use crate::motion::entrance::surgir;
use crate::popup_menu::{Rolavel, comeca_com, cortina, linha_da_lista};
use crate::unfold::{Desdobra, superficie};
use crate::warning::Alerta;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escolheu(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lista {
    Fechada,
    Aberta { destaque: Option<usize> },
}

pub struct Seletor {
    nome: SharedString,
    exemplo: SharedString,
    opcoes: Vec<SharedString>,
    escolhida: Option<usize>,
    lista: Lista,
    alerta: Alerta,
    desdobra: Desdobra,
    uso: Uso,
    foco: FocusHandle,
    foco_da_lista: FocusHandle,
}

impl EventEmitter<Escolheu> for Seletor {}

impl Focusable for Seletor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Seletor {
    pub fn novo(
        nome: impl Into<SharedString>,
        opcoes: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            nome: nome.into(),
            exemplo: "Escolher".into(),
            opcoes: opcoes.into_iter().map(Into::into).collect(),
            escolhida: None,
            lista: Lista::Fechada,
            alerta: Alerta::default(),
            desdobra: Desdobra::pronta(),
            uso: Uso::Livre,
            foco: cx.focus_handle().tab_stop(true),
            foco_da_lista: cx.focus_handle(),
        }
    }

    pub fn exemplo(mut self, exemplo: impl Into<SharedString>) -> Self {
        self.exemplo = exemplo.into();
        self
    }

    pub fn escolhida(&self) -> Option<usize> {
        self.escolhida
    }

    pub fn escolher(&mut self, indice: Option<usize>, cx: &mut Context<Self>) {
        self.escolhida = indice.filter(|indice| *indice < self.opcoes.len());
        cx.notify();
    }

    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>) {
        self.alerta.trocar(erro, cx);
        cx.notify();
    }

    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.uso = Uso::Desativado(motivo.into());
        self.lista = Lista::Fechada;
        cx.notify();
    }

    pub fn ativar(&mut self, cx: &mut Context<Self>) {
        self.uso = Uso::Livre;
        cx.notify();
    }

    fn abrir(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.lista = Lista::Aberta {
            destaque: self.escolhida.or(Some(0)),
        };
        self.desdobra = Desdobra::da_mao(janela, cx);
        self.foco_da_lista.focus(janela, cx);
        cx.notify();
    }

    fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.lista = Lista::Fechada;
        self.foco.focus(janela, cx);
        cx.notify();
    }

    fn alternar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        match self.lista {
            Lista::Fechada => self.abrir(janela, cx),
            Lista::Aberta { .. } => self.fechar(janela, cx),
        }
    }

    fn confirmar(&mut self, indice: usize, janela: &mut Window, cx: &mut Context<Self>) {
        self.escolher(Some(indice), cx);
        self.fechar(janela, cx);
        cx.emit(Escolheu(indice));
    }

    fn destacar(&mut self, destaque: Option<usize>, cx: &mut Context<Self>) {
        if self.lista != (Lista::Aberta { destaque }) {
            self.lista = Lista::Aberta { destaque };
            cx.notify();
        }
    }

    fn teclar_fechado(
        &mut self,
        evento: &KeyDownEvent,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let abre = matches!(evento.keystroke.key.as_str(), "up" | "down");
        if abre && self.lista == Lista::Fechada && !evento.keystroke.modifiers.modified() {
            self.abrir(janela, cx);
            cx.stop_propagation();
        }
    }

    fn teclar_aberto(
        &mut self,
        evento: &KeyDownEvent,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Lista::Aberta { destaque } = self.lista else {
            return;
        };
        if evento.keystroke.modifiers.modified() {
            return;
        }
        let total = self.opcoes.len();
        let todas = |_| true;
        match evento.keystroke.key.as_str() {
            "down" => self.destacar(vizinho(destaque, Sentido::Seguinte, total, todas), cx),
            "up" => self.destacar(vizinho(destaque, Sentido::Anterior, total, todas), cx),
            "home" => self.destacar(vizinho(None, Sentido::Seguinte, total, todas), cx),
            "end" => self.destacar(vizinho(None, Sentido::Anterior, total, todas), cx),
            "enter" | "space" => {
                if let Some(destaque) = destaque {
                    self.confirmar(destaque, janela, cx);
                }
            }
            letra => {
                let achada = vizinho(destaque, Sentido::Seguinte, total, |indice| {
                    comeca_com(&self.opcoes[indice], letra)
                });
                if achada.is_some() {
                    self.destacar(achada, cx);
                }
            }
        }
        cx.stop_propagation();
    }

    fn lista_aberta(
        &self,
        destaque: Option<usize>,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let limite = janela.viewport_size().height - px(2.0 * espaco::E8);
        let (desdobra, agora) = (self.desdobra, agora(cx));
        desdobra.acompanhar(self.opcoes.len(), janela, cx);
        let opcoes: Vec<_> = self
            .opcoes
            .iter()
            .enumerate()
            .map(|(indice, opcao)| {
                let escolhida = self.escolhida == Some(indice);
                let cor = cx.tema().texto_acento;
                let conteudo = div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(espaco::E4))
                    .child(if escolhida {
                        Icone::Certo.desenhar(cor).into_any_element()
                    } else {
                        div().flex_none().size(px(altura::ICONE)).into_any_element()
                    })
                    .child(div().flex_1().min_w_0().truncate().child(opcao.clone()));
                linha_da_lista(
                    ("opcao", indice),
                    Role::ListBoxOption,
                    opcao.clone(),
                    Estado::from(destaque == Some(indice)),
                    cx,
                )
                .aria_selected(escolhida)
                .child(surgir(conteudo, desdobra.chegada_da_linha(indice, agora)))
                .on_mouse_move(cx.listener(move |seletor, _, _, cx| {
                    seletor.destacar(Some(indice), cx);
                }))
                .on_click(cx.listener(move |seletor, _, janela, cx| {
                    seletor.confirmar(indice, janela, cx);
                }))
                .into_any_element()
            })
            .collect();
        superficie(desdobra, cx)
            .id("lista")
            .role(Role::ListBox)
            .aria_label(self.nome.clone())
            .track_focus(&self.foco_da_lista)
            .w_full()
            .max_h(limite)
            .on_key_down(cx.listener(Self::teclar_aberto))
            .on_action(cx.listener(|seletor, _: &Fechar, janela, cx| {
                seletor.fechar(janela, cx);
            }))
            .child(Rolavel::novo("opcoes", opcoes))
    }
}

impl Render for Seletor {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.tema();
        let escolhida = self.escolhida.map(|indice| self.opcoes[indice].clone());
        let cor = match escolhida {
            Some(_) => tema.texto.forte,
            None => tema.texto.fraco,
        };
        let mostrado = escolhida.clone().unwrap_or_else(|| self.exemplo.clone());
        let aberto = self.lista != Lista::Fechada;
        let livre = self.uso.livre();
        let gatilho = Peca::nova("seletor", Role::ComboBox, self.nome.clone(), raio::CONTROLE)
            .tons(Tons {
                repouso: Some(tema.fundo.controle),
                hover: Some(tema.fundo.controle_hover),
                bicada: Some(tema.fundo.controle),
            })
            .montar_com_foco(
                com_estilo(div(), texto::CORPO_MEDIO),
                &self.uso,
                &self.foco,
                janela,
                cx,
            )
            .aria_value(mostrado.clone())
            .aria_expanded(aberto)
            .when_some(self.alerta.frase(), |gatilho, erro| {
                gatilho.aria_description(erro)
            })
            .flex()
            .items_center()
            .gap(px(espaco::E4))
            .w_full()
            .h(px(altura::CONTROLE))
            .pl(px(espaco::E8))
            .pr(px(espaco::E4))
            .rounded(px(raio::CONTROLE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(tinta(cor))
                    .child(mostrado),
            )
            .child(Icone::Baixo.desenhar(tema.texto.medio))
            .when(livre, |gatilho| {
                gatilho
                    .on_key_down(cx.listener(Self::teclar_fechado))
                    .on_click(cx.listener(|seletor, _, janela, cx| seletor.alternar(janela, cx)))
            });
        let raiz = div()
            .relative()
            .w_full()
            .child(gatilho.children(self.alerta.contorno(raio::CONTROLE)));
        let raiz = match self.lista {
            Lista::Fechada => raiz,
            Lista::Aberta { destaque } => {
                let lista = self.lista_aberta(destaque, janela, cx);
                let seletor = cx.entity();
                raiz.child(cortina(Camada::Menu, move |janela, cx| {
                    seletor.update(cx, |seletor, cx| seletor.fechar(janela, cx));
                }))
                .child(suspender(
                    lista,
                    Posicao::AbaixoComAMesmaLargura,
                    Camada::Menu,
                ))
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(px(espaco::E4))
            .w_full()
            .child(raiz)
            .children(self.alerta.legenda(janela, cx))
    }
}
