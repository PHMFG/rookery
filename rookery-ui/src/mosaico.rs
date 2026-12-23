use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::accesskit::{self, NodeId};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, BorderStyle, Bounds, Context, Corners, Div, Entity, EventEmitter,
    ExternalDragPayload, FileDragPaths, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Pixels,
    Point, Render, Role, ScrollEvent, Size, Stateful, StatefulInteractiveElement, Styled, Task,
    Window, canvas, div, fill, point, px, quad, size, transparent_black,
};
use rookery_tokens::{Cor, altura, espaco, raio};

use crate::aparencia::{ComTema, glifo, tinta};
use crate::dica::Dica;
use crate::disposicao::{Direcao, Disposicao, Lugar};
use crate::editor::EscolherTudo;
use crate::imagem::{self, Miniatura};
use crate::medida;
use crate::peca::{cor_do_anel, foco_visivel};
use crate::selecao::{Escolha, Selecao};
use crate::teclado::Fechar;

const CONTEXTO: &str = "Mosaico";
const COLUNA_INICIAL: f32 = 180.0;
const COLUNA_MINIMA: f32 = 120.0;
const COLUNA_MAXIMA: f32 = 320.0;
const MARGEM: f64 = espaco::E12 as f64;
const TELAS_DE_FOLGA: f64 = 0.5;
const LINHA_DA_RODA: f32 = 40.0;
const LADO_DO_GLIFO: f32 = 10.0;
const ABERTURAS_POR_VEZ: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub largura: f32,
    pub altura: f32,
    pub cor: Cor,
}

pub trait Acervo: Send + Sync + 'static {
    fn total(&self) -> usize;
    fn quadro(&self, indice: usize) -> Quadro;
    fn miniatura(&self, indice: usize) -> Option<Vec<u8>>;

    fn nome(&self, indice: usize) -> String {
        format!("Item {}", indice + 1)
    }
}

pub(crate) fn ligar(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-a", EscolherTudo, Some(CONTEXTO))]);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventoDoMosaico {
    MudouSelecao,
    Abriu(usize),
    PediuPrevia(usize),
    PediuMenu(Point<Pixels>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItensArrastados(pub Selecao);

type Caminhos = Rc<dyn Fn(&Selecao, &mut App) -> Vec<PathBuf>>;

enum Imagem {
    Abrindo { _tarefa: Task<()> },
    Pronta(Miniatura),
    Ausente,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contagem {
    pub visiveis: usize,
    pub visiveis_prontas: usize,
    pub na_memoria: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marca {
    Nenhuma,
    EmFoco,
    Escolhido,
}

struct Pintura {
    indice: usize,
    lugar: Bounds<Pixels>,
    cor: Cor,
    imagem: Option<Miniatura>,
    marca: Marca,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AoSoltar {
    Nada,
    EscolherSo(usize),
    Tirar(usize),
}

struct Falado {
    indice: usize,
    no: accesskit::Node,
    chave: Option<NodeId>,
}

type Falados = Rc<RefCell<Vec<Falado>>>;

pub struct Mosaico {
    acervo: Arc<dyn Acervo>,
    disposicao: Option<(Pixels, Disposicao)>,
    imagens: HashMap<usize, Imagem>,
    fila: VecDeque<usize>,
    coluna_minima: f32,
    canto: Point<Pixels>,
    altura_da_janela: f64,
    rolagem: f64,
    contagem: Contagem,
    primeiro_visivel: Option<usize>,
    escolha: Escolha,
    apertado: Option<AoSoltar>,
    caminhos: Option<Caminhos>,
    foco: FocusHandle,
}

impl EventEmitter<EventoDoMosaico> for Mosaico {}

impl Focusable for Mosaico {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Mosaico {
    pub fn novo(acervo: Arc<dyn Acervo>, cx: &mut Context<Self>) -> Self {
        Self {
            acervo,
            disposicao: None,
            imagens: HashMap::new(),
            fila: VecDeque::new(),
            coluna_minima: COLUNA_INICIAL,
            canto: Point::default(),
            altura_da_janela: 0.0,
            rolagem: 0.0,
            contagem: Contagem::default(),
            primeiro_visivel: None,
            escolha: Escolha::default(),
            apertado: None,
            caminhos: None,
            foco: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn arrastar_arquivos(
        mut self,
        caminhos: impl Fn(&Selecao, &mut App) -> Vec<PathBuf> + 'static,
    ) -> Self {
        self.caminhos = Some(Rc::new(caminhos));
        self
    }

    pub fn trocar_coluna(&mut self, minima: f32, cx: &mut Context<Self>) {
        self.coluna_minima = minima.clamp(COLUNA_MINIMA, COLUNA_MAXIMA);
        self.disposicao = None;
        cx.notify();
    }

    pub fn selecao(&self) -> &Selecao {
        self.escolha.selecao()
    }

    pub fn trocar_selecao(&mut self, selecao: Selecao, cx: &mut Context<Self>) {
        self.escolher(cx, |escolha| escolha.trocar(selecao));
    }

    pub fn revelar(&mut self, indice: usize, cx: &mut Context<Self>) {
        let Some((_, disposicao)) = &self.disposicao else {
            return;
        };
        if let Some(lugar) = disposicao.lugar_do(indice) {
            let fim = lugar.topo + f64::from(lugar.altura) + 2.0 * MARGEM;
            let nova = self
                .rolagem
                .max(fim - self.altura_da_janela)
                .min(lugar.topo);
            self.rolar_ate(nova, cx);
        }
    }

    fn escolher(&mut self, cx: &mut Context<Self>, mudar: impl FnOnce(&mut Escolha)) {
        let antes = self.escolha.selecao().clone();
        mudar(&mut self.escolha);
        if *self.escolha.selecao() != antes {
            cx.emit(EventoDoMosaico::MudouSelecao);
        }
        cx.notify();
    }

    fn em_foco(&self) -> Option<usize> {
        self.escolha.em_foco().or(self.primeiro_visivel)
    }

    fn item_em(&self, ponto: Point<Pixels>) -> Option<usize> {
        let (_, disposicao) = self.disposicao.as_ref()?;
        let dentro = ponto - self.canto;
        let x = f32::from(dentro.x) - espaco::E12;
        let y = f64::from(f32::from(dentro.y)) - MARGEM + self.rolagem;
        disposicao.no_ponto(x, y).map(|lugar| lugar.indice)
    }

    fn apertar(&mut self, evento: &MouseDownEvent, _janela: &mut Window, cx: &mut Context<Self>) {
        let teclas = evento.modifiers;
        let Some(indice) = self.item_em(evento.position) else {
            if !teclas.platform && !teclas.shift {
                self.trocar_selecao(Selecao::nenhuma(), cx);
            }
            return;
        };
        if evento.click_count == 2 {
            cx.emit(EventoDoMosaico::Abriu(indice));
            return;
        }
        let escolhido = self.selecao().contem(indice);
        let ao_soltar = match (teclas.shift, teclas.platform, escolhido) {
            (true, _, _) => {
                self.escolher(cx, |escolha| escolha.estender_ate(indice));
                AoSoltar::Nada
            }
            (false, true, true) => AoSoltar::Tirar(indice),
            (false, true, false) => {
                self.escolher(cx, |escolha| escolha.somar(indice));
                AoSoltar::Nada
            }
            (false, false, true) => AoSoltar::EscolherSo(indice),
            (false, false, false) => {
                self.escolher(cx, |escolha| escolha.so(indice));
                AoSoltar::Nada
            }
        };
        self.apertado = Some(ao_soltar);
        cx.notify();
    }

    fn soltar(&mut self, _: &MouseUpEvent, _janela: &mut Window, cx: &mut Context<Self>) {
        match self.apertado.take() {
            Some(AoSoltar::EscolherSo(indice)) => {
                self.escolher(cx, |escolha| escolha.so(indice));
            }
            Some(AoSoltar::Tirar(indice)) => self.escolher(cx, |escolha| escolha.tirar(indice)),
            Some(AoSoltar::Nada) => cx.notify(),
            None => {}
        }
    }

    fn pedir_menu(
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

    fn teclar(&mut self, evento: &KeyDownEvent, _janela: &mut Window, cx: &mut Context<Self>) {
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
            self.escolher(cx, |escolha| escolha.so(destino));
        }
        self.revelar(destino, cx);
    }

    fn ao_lado(&self, direcao: Direcao) -> Option<usize> {
        let Some(atual) = self.escolha.em_foco() else {
            return self.primeiro_visivel;
        };
        let (_, disposicao) = self.disposicao.as_ref()?;
        disposicao.vizinho(atual, direcao)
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

    fn escolher_tudo(&mut self, _: &EscolherTudo, _janela: &mut Window, cx: &mut Context<Self>) {
        self.trocar_selecao(Selecao::da_faixa(0..self.acervo.total()), cx);
    }

    fn ao_fechar(&mut self, _: &Fechar, _janela: &mut Window, cx: &mut Context<Self>) {
        if self.selecao().vazia() {
            cx.propagate();
        } else {
            self.trocar_selecao(Selecao::nenhuma(), cx);
        }
    }

    pub fn trocar_acervo(
        &mut self,
        acervo: Arc<dyn Acervo>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.soltar_distantes(&[], janela);
        self.acervo = acervo;
        self.disposicao = None;
        self.primeiro_visivel = None;
        self.trocar_selecao(Selecao::nenhuma(), cx);
    }

    pub fn contagem(&self) -> Contagem {
        self.contagem
    }

    pub fn rolagem(&self) -> f64 {
        self.rolagem
    }

    pub fn rolagem_maxima(&self) -> f64 {
        let altura = self
            .disposicao
            .as_ref()
            .map_or(0.0, |(_, disposicao)| disposicao.altura());
        (altura + 2.0 * MARGEM - self.altura_da_janela).max(0.0)
    }

    pub fn rolar_ate(&mut self, posicao: f64, cx: &mut Context<Self>) {
        let nova = posicao.clamp(0.0, self.rolagem_maxima());
        if nova != self.rolagem {
            self.rolagem = nova;
            cx.notify();
        }
    }

    fn rodar(&mut self, evento: &ScrollEvent, _janela: &mut Window, cx: &mut Context<Self>) {
        let passo = evento.delta.pixel_delta(px(LINHA_DA_RODA)).y;
        self.rolar_ate(self.rolagem - f64::from(f32::from(passo)), cx);
    }

    fn arrumar(
        &mut self,
        area: Bounds<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Pintura> {
        self.medir(area.size);
        self.canto = area.origin;
        let Some((_, disposicao)) = &self.disposicao else {
            return Vec::new();
        };
        let inicio = self.rolagem - MARGEM;
        let fim = inicio + self.altura_da_janela;
        let folga = self.altura_da_janela * TELAS_DE_FOLGA;
        let visiveis: Vec<Lugar> = disposicao.na_faixa(inicio..fim).collect();
        let proximos: Vec<usize> = disposicao
            .na_faixa(inicio - folga..fim + folga)
            .map(|lugar| lugar.indice)
            .collect();
        self.soltar_distantes(&proximos, janela);
        self.fila = visiveis
            .iter()
            .map(|lugar| lugar.indice)
            .chain(proximos)
            .collect();
        self.abrir_da_fila(cx);
        self.primeiro_visivel = visiveis.first().map(|lugar| lugar.indice);
        let em_foco = self.em_foco().filter(|_| foco_visivel(&self.foco, janela));
        let pinturas: Vec<Pintura> = visiveis
            .iter()
            .map(|lugar| self.pintura(lugar, area, em_foco))
            .collect();
        self.contagem = Contagem {
            visiveis: pinturas.len(),
            visiveis_prontas: pinturas.iter().filter(|p| p.imagem.is_some()).count(),
            na_memoria: self.imagens.len(),
        };
        pinturas
    }

    fn medir(&mut self, area: Size<Pixels>) {
        self.altura_da_janela = f64::from(f32::from(area.height));
        if self
            .disposicao
            .as_ref()
            .is_some_and(|(largura, _)| *largura == area.width)
        {
            return;
        }
        let proporcoes = (0..self.acervo.total()).map(|indice| {
            let quadro = self.acervo.quadro(indice);
            quadro.altura / quadro.largura
        });
        let largura = f32::from(area.width) - 2.0 * espaco::E12;
        let disposicao = Disposicao::calcular(proporcoes, largura, self.coluna_minima, espaco::E12);
        self.disposicao = Some((area.width, disposicao));
        self.rolagem = self.rolagem.min(self.rolagem_maxima());
    }

    fn soltar_distantes(&mut self, proximos: &[usize], janela: &mut Window) {
        let distantes = self
            .imagens
            .extract_if(|indice, _| !proximos.contains(indice));
        for (_, imagem) in distantes {
            if let Imagem::Pronta(imagem) = imagem {
                let _ja_saiu = janela.drop_image(imagem.placa);
            }
        }
    }

    fn abrir_da_fila(&mut self, cx: &mut Context<Self>) {
        let mut abrindo = self
            .imagens
            .values()
            .filter(|imagem| matches!(imagem, Imagem::Abrindo { .. }))
            .count();
        while abrindo < ABERTURAS_POR_VEZ
            && let Some(indice) = self.fila.pop_front()
        {
            if !self.imagens.contains_key(&indice) {
                let tarefa = self.abrir(indice, cx);
                self.imagens
                    .insert(indice, Imagem::Abrindo { _tarefa: tarefa });
                abrindo += 1;
            }
        }
    }

    fn abrir(&self, indice: usize, cx: &mut Context<Self>) -> Task<()> {
        let acervo = Arc::clone(&self.acervo);
        let leitura = cx
            .background_executor()
            .spawn(async move { imagem::abrir(&acervo.miniatura(indice)?) });
        cx.spawn(async move |mosaico, cx| {
            let imagem = leitura.await.map_or(Imagem::Ausente, Imagem::Pronta);
            let _janela_fechou = mosaico.update(cx, |mosaico, cx| {
                mosaico.imagens.insert(indice, imagem);
                mosaico.abrir_da_fila(cx);
                cx.notify();
            });
        })
    }

    fn pintura(&self, lugar: &Lugar, area: Bounds<Pixels>, em_foco: Option<usize>) -> Pintura {
        let topo = (lugar.topo - self.rolagem) as f32 + espaco::E12;
        let origem = area.origin + point(px(lugar.x + espaco::E12), px(topo));
        Pintura {
            indice: lugar.indice,
            lugar: Bounds::new(origem, size(px(lugar.largura), px(lugar.altura))),
            cor: self.acervo.quadro(lugar.indice).cor,
            imagem: match self.imagens.get(&lugar.indice) {
                Some(Imagem::Pronta(imagem)) => Some(imagem.clone()),
                Some(Imagem::Abrindo { .. } | Imagem::Ausente) | None => None,
            },
            marca: if self.selecao().contem(lugar.indice) {
                Marca::Escolhido
            } else if em_foco == Some(lugar.indice) {
                Marca::EmFoco
            } else {
                Marca::Nenhuma
            },
        }
    }

    fn falar(&self, pinturas: &[Pintura], janela: &Window) -> (Vec<Falado>, Option<AnyElement>) {
        let em_foco = self.em_foco().filter(|_| self.foco.is_focused(janela));
        let total = self.acervo.total();
        let falados = pinturas
            .iter()
            .filter(|pintura| em_foco != Some(pintura.indice))
            .map(|pintura| Falado {
                indice: pintura.indice,
                no: no_do_item(pintura, self.acervo.nome(pintura.indice), total, janela),
                chave: None,
            })
            .collect();
        let atual = pinturas
            .iter()
            .find(|pintura| em_foco == Some(pintura.indice))
            .map(|pintura| item_em_foco(pintura, self.acervo.nome(pintura.indice), total));
        (falados, atual)
    }

    fn com_arrasto(&self, area: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let area = lembrar_onde_apertou(area);
        if self.apertado.is_none() || self.selecao().vazia() {
            return area;
        }
        let mosaico = cx.entity();
        area.on_drag(
            ItensArrastados(self.selecao().clone()),
            move |itens, _, _, cx| {
                mosaico.update(cx, |mosaico, _| mosaico.apertado = None);
                let quantos = match itens.0.quantos() {
                    1 => "1 item".to_owned(),
                    quantos => format!("{quantos} itens"),
                };
                cx.new(|_| Dica::nova(quantos))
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
}

fn lembrar_onde_apertou(area: Stateful<Div>) -> Stateful<Div> {
    area.on_aux_click(|_, _, _| {})
}

fn no_do_item(pintura: &Pintura, nome: String, total: usize, janela: &Window) -> accesskit::Node {
    let escala = janela.scale_factor();
    let em_pixels = |ponto: Pixels| f64::from(f32::from(ponto) * escala);
    let mut no = accesskit::Node::new(Role::ListBoxOption);
    no.set_label(nome);
    no.set_selected(pintura.marca == Marca::Escolhido);
    no.set_position_in_set(pintura.indice + 1);
    no.set_size_of_set(total);
    no.set_bounds(accesskit::Rect {
        x0: em_pixels(pintura.lugar.left()),
        y0: em_pixels(pintura.lugar.top()),
        x1: em_pixels(pintura.lugar.right()),
        y1: em_pixels(pintura.lugar.bottom()),
    });
    no.add_action(accesskit::Action::Click);
    no
}

fn item_em_foco(pintura: &Pintura, nome: String, total: usize) -> AnyElement {
    div()
        .id(("item", pintura.indice))
        .role(Role::ListBoxOption)
        .aria_label(nome)
        .aria_selected(pintura.marca == Marca::Escolhido)
        .aria_position_in_set(pintura.indice + 1)
        .aria_size_of_set(total)
        .aria_active_descendant()
        .w(pintura.lugar.size.width)
        .h(pintura.lugar.size.height)
        .into_any_element()
}

impl Render for Mosaico {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mosaico = cx.entity();
        let clicado = cx.entity();
        let falados = Falados::default();
        let (a_dizer, ditos) = (Rc::clone(&falados), Rc::clone(&falados));
        let area = div()
            .id("mosaico")
            .key_context(CONTEXTO)
            .role(Role::ListBox)
            .aria_label("Itens")
            .a11y_synthetic_children(move |arvore| {
                arvore.parent_node().set_multiselectable();
                for falado in falados.borrow_mut().iter_mut() {
                    let chave = arvore.synthetic_node_id(falado.indice);
                    if arvore.push_child(chave, falado.no.clone()) {
                        falado.chave = Some(chave);
                    }
                }
            })
            .track_focus(&self.foco)
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::rodar))
            .on_key_down(cx.listener(Self::teclar))
            .on_action(cx.listener(Self::escolher_tudo))
            .on_action(cx.listener(Self::ao_fechar))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::apertar))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::pedir_menu))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::soltar))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::soltar));
        self.com_arrasto(area, cx).child(
            canvas(
                move |area, janela, cx| {
                    let pinturas = arrumar(&mosaico, area, janela, cx);
                    let atual = falar(&mosaico, &pinturas, &a_dizer, janela, cx);
                    (pinturas, atual)
                },
                move |_, (pinturas, atual), janela, cx| {
                    pintar(pinturas, janela, cx);
                    if let Some(mut atual) = atual {
                        atual.paint(janela, cx);
                    }
                    ouvir_cliques(&clicado, &ditos.borrow(), janela);
                },
            )
            .size_full(),
        )
    }
}

fn arrumar(
    mosaico: &Entity<Mosaico>,
    area: Bounds<Pixels>,
    janela: &mut Window,
    cx: &mut App,
) -> Vec<Pintura> {
    mosaico.update(cx, |mosaico, cx| mosaico.arrumar(area, janela, cx))
}

fn falar(
    mosaico: &Entity<Mosaico>,
    pinturas: &[Pintura],
    falados: &Falados,
    janela: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    if !janela.is_a11y_active() {
        return None;
    }
    let (itens, atual) = mosaico.read(cx).falar(pinturas, janela);
    *falados.borrow_mut() = itens;
    let mut atual = atual?;
    let lugar = pinturas
        .iter()
        .find(|pintura| mosaico.read(cx).em_foco() == Some(pintura.indice))?
        .lugar;
    atual.prepaint_as_root(lugar.origin, lugar.size.map(Into::into), janela, cx);
    Some(atual)
}

fn ouvir_cliques(mosaico: &Entity<Mosaico>, falados: &[Falado], janela: &mut Window) {
    for falado in falados {
        let Some(chave) = falado.chave else {
            continue;
        };
        let (mosaico, indice) = (mosaico.clone(), falado.indice);
        janela.on_a11y_action(chave, accesskit::Action::Click, move |_, janela, cx| {
            mosaico.update(cx, |mosaico, cx| {
                mosaico.foco.focus(janela, cx);
                mosaico.escolher(cx, |escolha| escolha.so(indice));
            });
        });
    }
}

fn pintar(pinturas: Vec<Pintura>, janela: &mut Window, cx: &App) {
    let cantos = Corners::all(px(raio::CONTROLE));
    for pintura in pinturas {
        let (lugar, marca) = (pintura.lugar, pintura.marca);
        match pintura.imagem {
            Some(imagem) => {
                let placa = imagem.placa_em(lugar);
                let _sem_espaco_na_gpu =
                    janela.paint_image(lugar, placa, cantos, imagem.placa, 0, false);
            }
            None => janela.paint_quad(fill(lugar, tinta(pintura.cor)).corner_radii(cantos)),
        }
        if marca != Marca::Nenhuma {
            pintar_anel(lugar, janela, cx);
        }
        if marca == Marca::Escolhido {
            pintar_marca(lugar, janela, cx);
        }
    }
}

fn pintar_anel(lugar: Bounds<Pixels>, janela: &mut Window, cx: &App) {
    let fora = medida::ANEL + medida::FOLGA_DO_ANEL;
    let cor = cor_do_anel(janela, cx);
    janela.paint_quad(quad(
        lugar.dilate(px(fora)),
        px(raio::CONTROLE + fora),
        transparent_black(),
        px(medida::ANEL),
        tinta(cor),
        BorderStyle::Solid,
    ));
}

fn pintar_marca(lugar: Bounds<Pixels>, janela: &mut Window, cx: &App) {
    let tema = cx.tema();
    let lado = px(altura::CHIP);
    let origem = lugar.origin + point(px(espaco::E8), px(espaco::E8));
    let caixa = Bounds::new(origem, size(lado, lado));
    janela.paint_quad(fill(caixa, tinta(tema.acento)).corner_radii(px(raio::CELULA)));
    let desenho = caixa.dilate(px((LADO_DO_GLIFO - altura::CHIP) / 2.0));
    glifo(cx).pintar(desenho, tema.sobre_acento, janela);
}
