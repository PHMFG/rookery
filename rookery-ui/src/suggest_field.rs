mod announced;

use std::ops::Range;

use gpui::prelude::FluentBuilder;
use gpui::{
    Action, App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyBinding, KeyUpEvent, MouseButton, ParentElement, Pixels,
    Point, Render, Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Subscription, Window, div, point, px,
};
use rookery_tokens::{height, space, stroke};

use crate::appearance::{ComTema, tinta};
use crate::control::Estado;
use crate::editor::{Editor, Pendurada};
use crate::keyboard::{Confirmar, Fechar, Sentido, vizinho};
use crate::layer::{Camada, Posicao, suspender};
use crate::motion::clock::agora;
use crate::motion::entrance::surgir;
use crate::popup_menu::{Rolavel, linha_muda};
use crate::text_field::{Campo, EventoDoCampo};
use crate::unfold::{Desdobra, superficie};

const CONTEXTO: &str = "CampoComSugestoes";
const LINHAS_A_VISTA: usize = 8;
const MARGEM: f32 = space::S4 + stroke::THIN;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = campo_com_sugestoes, no_json)]
struct Destacar(Sentido);

pub(crate) fn ligar(cx: &mut App) {
    cx.bind_keys(
        [("up", Sentido::Anterior), ("down", Sentido::Seguinte)].map(|(teclas, sentido)| {
            KeyBinding::new(
                teclas,
                Destacar(sentido),
                Some("CampoComSugestoes > Editor"),
            )
        }),
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pedido {
    vez: u64,
    texto: SharedString,
}

impl Pedido {
    pub fn texto(&self) -> &str {
        &self.texto
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sugestao<C> {
    chave: C,
    nome: SharedString,
    numero: Option<u64>,
}

impl<C> Sugestao<C> {
    pub fn nova(chave: C, nome: impl Into<SharedString>) -> Self {
        Self {
            chave,
            nome: nome.into(),
            numero: None,
        }
    }

    pub fn numero(mut self, numero: u64) -> Self {
        self.numero = Some(numero);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventoDasSugestoes<C> {
    Mudou(Pedido),
    Escolheu(C),
    Confirmou(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Destaque<C> {
    Nenhum,
    Em(C),
    SaiuDaLista,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Enter {
    Solto,
    JaAgiu,
}

struct Lista<C> {
    opcoes: Vec<Sugestao<C>>,
    desdobra: Desdobra,
    alca: ScrollHandle,
    mostrar_destaque: bool,
}

pub struct CampoComSugestoes<C> {
    nome: SharedString,
    campo: Entity<Campo>,
    editor: Entity<Editor>,
    foco: FocusHandle,
    texto_avisado: SharedString,
    vez: u64,
    esperando: bool,
    lista: Option<Lista<C>>,
    destaque: Destaque<C>,
    sob_o_mouse: Option<C>,
    apertada: Option<C>,
    enter: Enter,
    _escutas: [Subscription; 3],
}

impl<C: Clone + PartialEq + 'static> EventEmitter<EventoDasSugestoes<C>> for CampoComSugestoes<C> {}

impl<C: 'static> Focusable for CampoComSugestoes<C> {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl<C: Clone + PartialEq + 'static> CampoComSugestoes<C> {
    pub fn novo(
        nome: impl Into<SharedString>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let nome = nome.into();
        let campo = cx.new(|cx| Campo::com_papel(nome.clone(), Role::EditableComboBox, cx));
        let editor = campo.read(cx).editor().clone();
        let foco = editor.read(cx).foco().clone();
        let peca = cx.weak_entity();
        editor.update(cx, |editor, _| {
            editor.pendurar(move |janela, cx| {
                peca.update(cx, |peca, cx| peca.pendurada(janela, cx))
                    .ok()
                    .flatten()
            });
        });
        let escutas = [
            cx.observe(&editor, |peca, _, cx| peca.conferir_texto(cx)),
            cx.subscribe(&campo, |peca, _, evento, cx| match evento {
                EventoDoCampo::Mudou => {}
                EventoDoCampo::Confirmou => peca.confirmar_texto(cx),
            }),
            cx.on_blur(&foco, janela, |peca, _, cx| {
                peca.enter = Enter::Solto;
                peca.encerrar(cx);
            }),
        ];
        Self {
            nome,
            campo,
            editor,
            foco,
            texto_avisado: SharedString::default(),
            vez: 0,
            esperando: false,
            lista: None,
            destaque: Destaque::Nenhum,
            sob_o_mouse: None,
            apertada: None,
            enter: Enter::Solto,
            _escutas: escutas,
        }
    }

    pub fn exemplo(self, exemplo: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.editor
            .update(cx, |editor, cx| editor.trocar_exemplo(exemplo.into(), cx));
        self
    }

    pub fn com_texto(mut self, texto: &str, cx: &mut Context<Self>) -> Self {
        self.trocar_texto(texto, cx);
        self
    }

    pub fn texto<'a>(&self, cx: &'a App) -> &'a str {
        self.campo.read(cx).texto(cx)
    }

    pub fn trocar_texto(&mut self, texto: &str, cx: &mut Context<Self>) {
        self.campo
            .update(cx, |campo, cx| campo.trocar_texto(texto, cx));
        self.texto_avisado = self.texto(cx).to_owned().into();
        self.encerrar(cx);
    }

    pub fn mostrar_erro(&mut self, erro: Option<SharedString>, cx: &mut Context<Self>) {
        self.campo
            .update(cx, |campo, cx| campo.mostrar_erro(erro, cx));
    }

    pub fn desativar(&mut self, motivo: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.campo
            .update(cx, |campo, cx| campo.desativar(motivo, cx));
        self.encerrar(cx);
    }

    pub fn ativar(&mut self, cx: &mut Context<Self>) {
        self.campo.update(cx, Campo::ativar);
    }

    pub fn sugerir(
        &mut self,
        pedido: &Pedido,
        opcoes: impl IntoIterator<Item = Sugestao<C>>,
        cx: &mut Context<Self>,
    ) {
        if !self.esperando || pedido.vez != self.vez {
            return;
        }
        let opcoes: Vec<_> = opcoes.into_iter().collect();
        if let Destaque::Em(chave) = &self.destaque
            && lugar_de(&opcoes, chave).is_none()
        {
            self.destaque = Destaque::SaiuDaLista;
        }
        self.sob_o_mouse = None;
        self.lista = match self.lista.take() {
            _ if opcoes.is_empty() => None,
            Some(antes) => Some(Lista {
                opcoes,
                mostrar_destaque: true,
                ..antes
            }),
            None => Some(Lista {
                opcoes,
                desdobra: Desdobra::de(None, cx),
                alca: ScrollHandle::new(),
                mostrar_destaque: true,
            }),
        };
        cx.notify();
    }

    fn conferir_texto(&mut self, cx: &mut Context<Self>) {
        let editor = self.editor.read(cx);
        if editor.texto() == self.texto_avisado.as_ref() {
            return;
        }
        let texto = SharedString::from(editor.texto().to_owned());
        let compondo = editor.compondo();
        self.largar_opcoes();
        self.enter = Enter::Solto;
        cx.notify();
        if compondo {
            return;
        }
        if let Some(lista) = &self.lista {
            lista.alca.set_offset(Point::default());
        }
        self.texto_avisado = texto.clone();
        self.vez += 1;
        self.esperando = true;
        cx.emit(EventoDasSugestoes::Mudou(Pedido {
            vez: self.vez,
            texto,
        }));
    }

    fn confirmar_texto(&mut self, cx: &mut Context<Self>) {
        self.encerrar(cx);
        self.enter = Enter::JaAgiu;
        let texto = self.texto(cx).to_owned().into();
        cx.emit(EventoDasSugestoes::Confirmou(texto));
    }

    fn encerrar(&mut self, cx: &mut Context<Self>) {
        self.esperando = false;
        self.lista = None;
        self.largar_opcoes();
        cx.notify();
    }

    fn largar_opcoes(&mut self) {
        self.destaque = Destaque::Nenhum;
        self.sob_o_mouse = None;
        self.apertada = None;
    }

    fn escolher(&mut self, chave: &C, cx: &mut Context<Self>) {
        let Some(opcao) = self.opcao(chave) else {
            return;
        };
        self.trocar_texto(&opcao.nome, cx);
        cx.emit(EventoDasSugestoes::Escolheu(opcao.chave));
    }

    fn opcao(&self, chave: &C) -> Option<Sugestao<C>> {
        let opcoes = &self.lista.as_ref()?.opcoes;
        opcoes.iter().find(|opcao| opcao.chave == *chave).cloned()
    }

    fn destacada(&self) -> Option<usize> {
        match (&self.lista, &self.destaque) {
            (Some(lista), Destaque::Em(chave)) => lugar_de(&lista.opcoes, chave),
            _ => None,
        }
    }

    fn destacar(
        &mut self,
        Destacar(sentido): &Destacar,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let atual = self.destacada();
        let compondo = self.editor.read(cx).compondo();
        let Some(lista) = self.lista.as_mut().filter(|_| !compondo) else {
            cx.propagate();
            return;
        };
        let total = lista.opcoes.len();
        if let Some(indice) = vizinho(atual, *sentido, total, |_| true) {
            self.destaque = Destaque::Em(lista.opcoes[indice].chave.clone());
            self.sob_o_mouse = None;
            lista.mostrar_destaque = true;
            cx.notify();
        }
    }

    fn ao_confirmar(&mut self, _: &Confirmar, _janela: &mut Window, cx: &mut Context<Self>) {
        if self.enter == Enter::JaAgiu {
            cx.stop_propagation();
            return;
        }
        match self.destaque.clone() {
            Destaque::Nenhum => return,
            Destaque::Em(chave) => self.escolher(&chave, cx),
            Destaque::SaiuDaLista => self.destaque = Destaque::Nenhum,
        }
        self.enter = Enter::JaAgiu;
        cx.stop_propagation();
    }

    fn ao_soltar_tecla(
        &mut self,
        evento: &KeyUpEvent,
        _janela: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        if evento.keystroke.key == "enter" {
            self.enter = Enter::Solto;
        }
    }

    fn ao_fechar(&mut self, _: &Fechar, _janela: &mut Window, cx: &mut Context<Self>) {
        if self.lista.is_none() {
            cx.propagate();
        }
        self.encerrar(cx);
    }

    fn pendurada(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> Option<Pendurada> {
        if !self.foco.is_focused(janela) {
            self.lista = None;
        }
        let destacada = self.destacada();
        let lista = self.lista.as_mut()?;
        let visivel = altura_a_vista(lista.opcoes.len(), janela);
        lista.acertar_rolagem(destacada, visivel);
        let lista = self.lista.as_ref()?;
        let vista = suspender(
            self.vista(lista, visivel, janela, cx),
            Posicao::AbaixoComAMesmaLargura,
            Camada::Menu,
        );
        let falada = janela
            .is_a11y_active()
            .then(|| self.falada(lista, visivel, cx));
        Some(Pendurada {
            descricao: quantas(lista.opcoes.len()),
            conteudo: div()
                .absolute()
                .inset_0()
                .child(vista)
                .children(falada)
                .into_any_element(),
        })
    }

    fn vista(
        &self,
        lista: &Lista<C>,
        visivel: Pixels,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        lista.desdobra.acompanhar(lista.opcoes.len(), janela, cx);
        let linhas: Vec<_> = lista
            .a_vista(visivel)
            .map(|indice| {
                let linha = self.linha(lista, indice, cx);
                linha.pr(respiro(lista.opcoes.len(), visivel))
            })
            .collect();
        let folha = div()
            .relative()
            .flex_none()
            .h(topo_da(lista.opcoes.len()))
            .children(linhas)
            .into_any_element();
        superficie(lista.desdobra, cx)
            .w_full()
            .h(visivel + px(2.0 * MARGEM))
            .capture_any_mouse_down(cx.listener(|peca, _, _, _| peca.apertada = None))
            .on_mouse_down_out(cx.listener(|peca, _, _, cx| peca.encerrar(cx)))
            .child(
                Rolavel::novo("sugestoes", vec![folha])
                    .com_alca(&lista.alca)
                    .mudo(),
            )
    }

    fn linha(&self, lista: &Lista<C>, indice: usize, cx: &Context<Self>) -> Stateful<Div> {
        let opcao = &lista.opcoes[indice];
        let pintada = match &self.destaque {
            Destaque::Em(chave) => Some(chave),
            Destaque::Nenhum | Destaque::SaiuDaLista => self.sob_o_mouse.as_ref(),
        };
        let pintada = pintada == Some(&opcao.chave);
        let tons = cx.tema().text;
        let cor_do_numero = if pintada { tons.medium } else { tons.weak };
        let conteudo = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(space::S8))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(opcao.nome.clone()),
            )
            .children(opcao.numero.map(|numero| {
                div()
                    .flex_none()
                    .text_color(tinta(cor_do_numero))
                    .child(numero.to_string())
            }));
        let [andar, sair, apertar, soltar] = [(); 4].map(|()| opcao.chave.clone());
        linha_muda(("sugestao", indice), Estado::from(pintada), cx)
            .absolute()
            .top(topo_da(indice))
            .left_0()
            .right_0()
            .child(surgir(
                conteudo,
                lista.desdobra.chegada_da_linha(indice, agora(cx)),
            ))
            .on_mouse_move(cx.listener(move |peca, _, _, cx| {
                peca.passar_o_mouse(Some(&andar), cx);
            }))
            .on_hover(cx.listener(move |peca, entrou, _, cx| {
                if !entrou && peca.sob_o_mouse.as_ref() == Some(&sair) {
                    peca.passar_o_mouse(None, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |peca, _, _, _| peca.apertada = Some(apertar.clone())),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |peca, _, _, cx| {
                    if peca.apertada.take() == Some(soltar.clone()) {
                        peca.escolher(&soltar, cx);
                    }
                }),
            )
    }

    fn passar_o_mouse(&mut self, por_cima_de: Option<&C>, cx: &mut Context<Self>) {
        if self.sob_o_mouse.as_ref() != por_cima_de {
            self.sob_o_mouse = por_cima_de.cloned();
            cx.notify();
        }
    }
}

impl<C> Lista<C> {
    fn a_vista(&self, visivel: Pixels) -> Range<usize> {
        let linha = height::CONTROL;
        let topo = -f32::from(self.alca.offset().y);
        let primeira = (topo / linha).floor().max(0.0) as usize;
        let depois = ((topo + f32::from(visivel)) / linha).ceil().max(0.0) as usize;
        primeira.min(self.opcoes.len())..depois.min(self.opcoes.len())
    }

    fn acertar_rolagem(&mut self, destacada: Option<usize>, visivel: Pixels) {
        let sobra = (topo_da(self.opcoes.len()) - visivel).max(px(0.0));
        let topo = -self.alca.offset().y;
        let topo = match destacada.filter(|_| self.mostrar_destaque) {
            Some(indice) => topo.min(topo_da(indice)).max(topo_da(indice + 1) - visivel),
            None => topo,
        };
        self.mostrar_destaque = false;
        self.alca
            .set_offset(point(px(0.0), -topo.clamp(px(0.0), sobra)));
    }
}

fn lugar_de<C: PartialEq>(opcoes: &[Sugestao<C>], chave: &C) -> Option<usize> {
    opcoes.iter().position(|opcao| opcao.chave == *chave)
}

fn quantas(total: usize) -> SharedString {
    match total {
        1 => "1 sugestão".into(),
        total => format!("{total} sugestões").into(),
    }
}

fn respiro(total: usize, visivel: Pixels) -> Pixels {
    let rola = topo_da(total) > visivel;
    px(if rola { space::S16 } else { space::S8 })
}

fn topo_da(indice: usize) -> Pixels {
    px(height::CONTROL) * indice as f32
}

fn altura_a_vista(total: usize, janela: &Window) -> Pixels {
    let margens = px(2.0 * (space::S8 + MARGEM));
    topo_da(total.min(LINHAS_A_VISTA)).min(janela.viewport_size().height - margens)
}

impl<C: Clone + PartialEq + 'static> Render for CampoComSugestoes<C> {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .when(self.lista.is_some(), |raiz| raiz.key_context(CONTEXTO))
            .w_full()
            .on_action(cx.listener(Self::destacar))
            .on_action(cx.listener(Self::ao_fechar))
            .capture_action(cx.listener(Self::ao_confirmar))
            .on_key_up(cx.listener(Self::ao_soltar_tecla))
            .child(self.campo.clone())
    }
}

#[cfg(test)]
mod testes {
    use gpui::{EntityInputHandler, TestAppContext, VisualTestContext};
    use rookery_tokens::{Brand, ColorMode};

    use super::*;
    use crate::scroll_bar;

    type Assunto = Entity<CampoComSugestoes<usize>>;

    fn com_foco(cx: &mut TestAppContext) -> (Assunto, &mut VisualTestContext) {
        cx.update(|cx| crate::iniciar(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("as fontes vêm no pacote");
        cx.add_window_view(|janela, cx| {
            let peca = CampoComSugestoes::novo("Assunto", janela, cx);
            peca.foco.focus(janela, cx);
            peca
        })
    }

    #[gpui::test]
    fn acento_pela_metade_nao_pede_opcoes(cx: &mut TestAppContext) {
        let (peca, cx) = com_foco(cx);
        let editor = peca.read_with(cx, |peca, _| peca.editor.clone());
        let compor = |cx: &mut VisualTestContext| {
            cx.update(|janela, cx| {
                editor.update(cx, |editor, cx| {
                    editor.replace_and_mark_text_in_range(None, "~", Some(1..1), janela, cx);
                });
            });
        };
        let avisado = |cx: &mut VisualTestContext| {
            peca.read_with(cx, |peca, _| (peca.vez, peca.texto_avisado.to_string()))
        };
        cx.simulate_input("p");
        compor(cx);
        assert_eq!(avisado(cx), (1, "p".to_owned()));
        cx.simulate_input("ã");
        assert_eq!(avisado(cx), (2, "pã".to_owned()));
        compor(cx);
        cx.update(|janela, cx| editor.update(cx, |editor, cx| editor.unmark_text(janela, cx)));
        assert_eq!(avisado(cx), (3, "pã~".to_owned()));
    }

    #[test]
    fn o_numero_so_se_afasta_quando_ha_barra_de_rolagem() {
        let visivel = topo_da(LINHAS_A_VISTA);
        assert_eq!(respiro(LINHAS_A_VISTA, visivel), px(space::S8));
        assert!(respiro(LINHAS_A_VISTA + 1, visivel) > px(scroll_bar::LARGURA));
    }

    #[gpui::test]
    fn a_lista_tem_a_altura_das_opcoes_ate_oito(cx: &mut TestAppContext) {
        let (peca, cx) = com_foco(cx);
        for (letra, total, linhas) in [("a", 3, 3), ("b", 8, 8), ("c", 9, 8)] {
            cx.simulate_input(letra);
            peca.update(cx, |peca, cx| {
                let (vez, texto) = (peca.vez, peca.texto_avisado.clone());
                let opcoes = (0..total).map(|chave| Sugestao::nova(chave, "opção"));
                peca.sugerir(&Pedido { vez, texto }, opcoes, cx);
            });
            cx.run_until_parked();
            peca.read_with(cx, |peca, _| {
                let alca = &peca.lista.as_ref().expect("a lista abriu").alca;
                assert_eq!(alca.bounds().size.height, topo_da(linhas));
                assert_eq!(alca.max_offset().y, topo_da(total - linhas));
            });
        }
    }
}
