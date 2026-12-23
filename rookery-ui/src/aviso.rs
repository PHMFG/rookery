use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::Live;
use gpui::prelude::FluentBuilder;
use gpui::{
    App, Context, Div, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, div, px,
};
use rookery_tokens::{curva, espaco, raio, tempo, texto, traco};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::botao::{Botao, Destaque};
use crate::camada::{Camada, Posicao, suspender};
use crate::icone::Icone;
use crate::medida;
use crate::movimento::compasso::{agora, no_proximo_quadro, parado};
use crate::movimento::curva::entre;
use crate::movimento::marcha::Deslize;
use crate::progresso::Progresso;

const PERCURSO: f32 = medida::FAIXA + espaco::E24;

type Acao = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
struct Oferta {
    rotulo: SharedString,
    acao: Acao,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tom {
    Comum,
    Erro,
    Andamento(f32),
}

#[derive(Clone)]
pub struct Aviso {
    frase: SharedString,
    tom: Tom,
    oferta: Option<Oferta>,
}

impl Aviso {
    pub fn novo(frase: impl Into<SharedString>) -> Self {
        Self::com_tom(frase.into(), Tom::Comum)
    }

    pub fn erro(frase: impl Into<SharedString>) -> Self {
        Self::com_tom(frase.into(), Tom::Erro)
    }

    pub fn andamento(frase: impl Into<SharedString>, fracao: f32) -> Self {
        Self::com_tom(frase.into(), Tom::Andamento(fracao))
    }

    fn com_tom(frase: SharedString, tom: Tom) -> Self {
        Self {
            frase,
            tom,
            oferta: None,
        }
    }

    pub fn oferecer(
        mut self,
        rotulo: impl Into<SharedString>,
        acao: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.oferta = Some(Oferta {
            rotulo: rotulo.into(),
            acao: Rc::new(acao),
        });
        self
    }

    fn duracao(&self) -> Option<Duration> {
        match (self.tom, &self.oferta) {
            (Tom::Andamento(_), _) => None,
            (Tom::Comum | Tom::Erro, Some(_)) => Some(medida::AVISO_COM_DESFAZER),
            (Tom::Comum | Tom::Erro, None) => Some(medida::AVISO_SIMPLES),
        }
    }
}

struct Saida {
    aviso: Aviso,
    deslize: Deslize,
}

pub struct Avisos {
    atual: Option<Aviso>,
    entrada: Option<Deslize>,
    saida: Option<Saida>,
    foco_da_oferta: FocusHandle,
    espera: Option<Task<()>>,
}

impl Avisos {
    pub fn novos(cx: &mut Context<Self>) -> Self {
        Self {
            atual: None,
            entrada: None,
            saida: None,
            foco_da_oferta: cx.focus_handle().tab_stop(true),
            espera: None,
        }
    }

    pub fn aberto(&self) -> bool {
        self.atual.is_some()
    }

    pub fn mostrar(&mut self, aviso: Aviso, janela: &mut Window, cx: &mut Context<Self>) {
        if self.atual.is_none() && !parado(cx) {
            self.entrada = Some(Deslize::novo(tempo::RESPOSTA, agora(cx)));
        }
        self.saida = None;
        self.atual = Some(aviso);
        self.contar(janela, cx);
        cx.notify();
    }

    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.foco_da_oferta.is_focused(janela) {
            janela.blur(cx);
        }
        let anima = !parado(cx);
        self.saida = self.atual.take().filter(|_| anima).map(|aviso| Saida {
            aviso,
            deslize: Deslize::novo(tempo::RESPOSTA, agora(cx)),
        });
        self.entrada = None;
        self.espera = None;
        cx.notify();
    }

    fn contar(&mut self, janela: &Window, cx: &mut Context<Self>) {
        let duracao = self.atual.as_ref().and_then(Aviso::duracao);
        self.espera = duracao.map(|duracao| {
            cx.spawn_in(janela, async move |avisos, cx| {
                cx.background_executor().timer(duracao).await;
                let _janela_fechou = avisos.update_in(cx, Self::acabou_o_tempo);
            })
        });
    }

    fn acabou_o_tempo(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if self.foco_da_oferta.is_focused(janela) {
            self.contar(janela, cx);
        } else {
            self.fechar(janela, cx);
        }
    }

    fn passar(&mut self, em_cima: &bool, janela: &mut Window, cx: &mut Context<Self>) {
        if *em_cima {
            self.espera = None;
        } else {
            self.contar(janela, cx);
        }
    }

    fn aceitar(&mut self, acao: &Acao, janela: &mut Window, cx: &mut Context<Self>) {
        self.fechar(janela, cx);
        let acao = Rc::clone(acao);
        janela.defer(cx, move |janela, cx| acao(janela, cx));
    }

    fn descida(&mut self, janela: &Window, cx: &App) -> f32 {
        let agora = agora(cx);
        self.entrada = self.entrada.filter(|entrada| !entrada.acabou(agora));
        if self
            .saida
            .as_ref()
            .is_some_and(|saida| saida.deslize.acabou(agora))
        {
            self.saida = None;
        }
        match (self.entrada, &self.saida) {
            (Some(entrada), _) => {
                no_proximo_quadro(janela);
                entre(PERCURSO, 0.0, entrada.andado(curva::MOLA, agora))
            }
            (None, Some(saida)) => {
                no_proximo_quadro(janela);
                entre(0.0, PERCURSO, saida.deslize.andado(curva::ARRANCADA, agora))
            }
            (None, None) => 0.0,
        }
    }

    fn cartao(&self, aviso: &Aviso, cx: &mut Context<Self>) -> impl IntoElement {
        let papel = match aviso.tom {
            Tom::Erro => Role::Alert,
            Tom::Comum | Tom::Andamento(_) => Role::Status,
        };
        desenho(aviso, cx)
            .id("aviso")
            .role(papel)
            .aria_label(aviso.frase.clone())
            .a11y_synthetic_children(|arvore| arvore.parent_node().set_live(Live::Polite))
            .occlude()
            .on_hover(cx.listener(Self::passar))
            .children(aviso.oferta.clone().map(|oferta| {
                Botao::novo("oferta", oferta.rotulo)
                    .destaque(Destaque::Fantasma)
                    .foco(&self.foco_da_oferta)
                    .ao_clicar(cx.listener(move |avisos, _, janela, cx| {
                        avisos.aceitar(&oferta.acao, janela, cx);
                    }))
            }))
    }

    fn cartao_de_saida(aviso: &Aviso, cx: &App) -> impl IntoElement + use<> {
        desenho(aviso, cx).id("saindo").children(
            aviso
                .oferta
                .clone()
                .map(|oferta| Botao::novo("oferta", oferta.rotulo).destaque(Destaque::Fantasma)),
        )
    }
}

fn desenho(aviso: &Aviso, cx: &App) -> Div {
    let tema = cx.tema();
    com_estilo(div(), texto::CORPO_MEDIO)
        .flex()
        .items_center()
        .gap(px(espaco::E8))
        .h(px(medida::FAIXA))
        .max_w_full()
        .pl(px(espaco::E12))
        .pr(px(match aviso.oferta {
            Some(_) => espaco::E8,
            None => espaco::E12,
        }))
        .rounded(px(raio::FLUTUANTE))
        .bg(tinta(tema.fundo.flutuante))
        .border(px(traco::FINO))
        .border_color(tinta(tema.borda.sutil))
        .shadow(medida::flutua())
        .text_color(tinta(tema.texto.forte))
        .when(aviso.tom == Tom::Erro, |cartao| {
            cartao.child(Icone::Aviso.desenhar(tema.sinal.erro))
        })
        .child(div().min_w_0().truncate().child(aviso.frase.clone()))
        .map(|cartao| match aviso.tom {
            Tom::Andamento(fracao) => {
                cartao.child(Progresso::novo("andamento", aviso.frase.clone(), fracao))
            }
            Tom::Comum | Tom::Erro => cartao,
        })
}

impl Render for Avisos {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let descida = self.descida(janela, cx);
        let cartao = match (self.atual.clone(), &self.saida) {
            (Some(aviso), _) => Some(self.cartao(&aviso, cx).into_any_element()),
            (None, Some(saida)) => Some(Self::cartao_de_saida(&saida.aviso, cx).into_any_element()),
            (None, None) => None,
        };
        div().absolute().inset_0().children(
            cartao.map(|cartao| suspender(cartao, Posicao::NaBase { descida }, Camada::Aviso)),
        )
    }
}
