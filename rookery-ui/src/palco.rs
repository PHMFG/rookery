use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    AnyElement, AnyView, App, Bounds, ContentMask, Context, Element, ElementId, Entity, Global,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement,
    Pixels, Point, Render, Style, Styled, WeakEntity, Window, WindowId, canvas, div, point, px,
    relative,
};
use rookery_tokens::{Cor, Tema, celula, curva, frente, tempo};

use crate::aparencia::{Noite, Papel, em_cena, lado_da_noite, noite, tema_final};
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::frente::Lado;
use crate::movimento::voo::Voo;

#[derive(Default)]
struct Bastidores {
    palcos: RefCell<HashMap<WindowId, WeakEntity<Palco>>>,
    lugares: RefCell<HashMap<(WindowId, ElementId), Bounds<Pixels>>>,
    pousos: RefCell<HashMap<(WindowId, ElementId), Instant>>,
    glifos: RefCell<HashMap<WindowId, Point<Pixels>>>,
}

impl Global for Bastidores {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pouso {
    Nenhum,
    AindaNoAr,
    Aceso,
}

pub(crate) fn ligar(cx: &mut App) {
    cx.set_global(Bastidores::default());
}

fn da_janela(janela: &Window) -> WindowId {
    janela.window_handle().window_id()
}

pub(crate) fn marcar_glifo(meio: Point<Pixels>, janela: &Window, cx: &App) {
    cx.global::<Bastidores>()
        .glifos
        .borrow_mut()
        .insert(da_janela(janela), meio);
}

pub(crate) fn lugar_do_glifo(janela: &Window, cx: &App) -> Option<Point<Pixels>> {
    cx.global::<Bastidores>()
        .glifos
        .borrow()
        .get(&da_janela(janela))
        .copied()
}

pub(crate) fn marcar_lugar(id: ElementId) -> impl IntoElement {
    canvas(
        move |area, janela, cx| {
            cx.global::<Bastidores>()
                .lugares
                .borrow_mut()
                .insert((da_janela(janela), id), area);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset(px(0.0))
}

pub(crate) fn pouso_em(id: &ElementId, janela: &mut Window, cx: &App) -> Pouso {
    let agora = agora(cx);
    let pouso = pouso_agora(id, agora, janela, cx);
    if pouso != Pouso::Nenhum {
        na_batida(Some(agora + tempo::BATIDA), janela, cx);
    }
    pouso
}

fn pouso_agora(id: &ElementId, agora: Instant, janela: &Window, cx: &App) -> Pouso {
    let chave = (da_janela(janela), id.clone());
    let mut pousos = cx.global::<Bastidores>().pousos.borrow_mut();
    match pousos.get(&chave) {
        None => Pouso::Nenhum,
        Some(quando) if agora < *quando => Pouso::AindaNoAr,
        Some(quando) if agora < *quando + tempo::AVISO => Pouso::Aceso,
        Some(_) => {
            pousos.remove(&chave);
            Pouso::Nenhum
        }
    }
}

pub(crate) fn acender(id: ElementId, quando: Instant, janela: &mut Window, cx: &App) {
    cx.global::<Bastidores>()
        .pousos
        .borrow_mut()
        .insert((da_janela(janela), id), quando);
    janela.refresh();
}

pub fn migrar(
    partida: Bounds<Pixels>,
    pasta: impl Into<ElementId>,
    cores: [Cor; 3],
    janela: &mut Window,
    cx: &mut App,
) {
    let pasta = pasta.into();
    let agora = agora(cx);
    let chave = (da_janela(janela), pasta.clone());
    let bastidores = cx.global::<Bastidores>();
    let lugar = bastidores.lugares.borrow().get(&chave).copied();
    let palco = bastidores
        .palcos
        .borrow()
        .get(&chave.0)
        .and_then(WeakEntity::upgrade);
    let (Some(palco), Some(lugar), false) = (palco, lugar, parado(cx)) else {
        return acender(pasta, agora, janela, cx);
    };
    let meio = lugar.size.height / 2.0;
    let voo = Voo::novo(partida, lugar.origin + point(meio, meio), cores, agora);
    palco.update(cx, |palco, cx| {
        palco.voos.push(voo);
        cx.notify();
    });
    acender(pasta, agora + tempo::TRAVESSIA, janela, cx);
}

pub struct Palco {
    conteudo: AnyView,
    voos: Vec<Voo>,
}

impl Palco {
    pub fn novo(conteudo: impl Into<AnyView>, janela: &Window, cx: &mut Context<Self>) -> Self {
        let palco = cx.weak_entity();
        cx.global::<Bastidores>()
            .palcos
            .borrow_mut()
            .insert(da_janela(janela), palco);
        Self {
            conteudo: conteudo.into(),
            voos: Vec::new(),
        }
    }
}

fn pintar_voos(palco: &Entity<Palco>, janela: &mut Window, cx: &mut App) {
    let agora = agora(cx);
    let proxima = palco.update(cx, |palco, _| {
        palco.voos.retain(|voo| !voo.acabou(agora));
        for voo in &palco.voos {
            voo.pintar(agora, janela);
        }
        palco.voos.iter().filter_map(|voo| voo.proxima(agora)).min()
    });
    na_batida(proxima, janela, cx);
}

impl Render for Palco {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palco = cx.entity();
        let voos = (!self.voos.is_empty()).then(|| {
            let ceu = canvas(
                |_, _, _| (),
                move |_, (), janela, cx| pintar_voos(&palco, janela, cx),
            );
            gpui::deferred(ceu.absolute().inset(px(0.0)))
                .with_priority(crate::camada::Camada::Aviso as usize)
        });
        div()
            .relative()
            .size_full()
            .child(Cena {
                conteudo: self.conteudo.clone(),
                vivo: None,
                fantasma: None,
                noite: None,
            })
            .children(voos)
    }
}

struct Cena {
    conteudo: AnyView,
    vivo: Option<AnyElement>,
    fantasma: Option<AnyElement>,
    noite: Option<Noite>,
}

impl Cena {
    fn por_partes<R>(
        &mut self,
        janela: &mut Window,
        cx: &mut App,
        mut fazer: impl FnMut(&mut AnyElement, &mut Window, &mut App) -> R,
    ) -> Vec<R> {
        let mut feitos = Vec::new();
        if let (Some(noite), Some(fantasma)) = (self.noite, &mut self.fantasma) {
            feitos.push(em_cena(noite.antes, Papel::Fantasma, cx, |cx| {
                fazer(fantasma, janela, cx)
            }));
        }
        if let Some(vivo) = &mut self.vivo {
            let tema: Tema = tema_final(cx);
            feitos.push(if self.noite.is_some() {
                em_cena(tema, Papel::Vivo, cx, |cx| fazer(vivo, janela, cx))
            } else {
                fazer(vivo, janela, cx)
            });
        }
        feitos
    }

    fn divisa(&self, area: Bounds<Pixels>, agora: Instant) -> Option<[Bounds<Pixels>; 2]> {
        let noite = self.noite?;
        let linhas = f32::from(area.size.height) / celula::MOVIMENTO;
        let andado = noite.marcha.andado(curva::S, agora);
        let passadas = andado * (linhas + frente::JANELA) - frente::JANELA / 2.0;
        let passadas = px(passadas.round() * celula::MOVIMENTO)
            .max(px(0.0))
            .min(area.size.height);
        let cortar = |y: Pixels| {
            [
                Bounds::from_corners(area.origin, point(area.right(), y)),
                Bounds::from_corners(point(area.left(), y), area.bottom_right()),
            ]
        };
        Some(match lado_da_noite(&noite) {
            Lado::Baixo => cortar(area.bottom() - passadas),
            _ => {
                let [de_cima, de_baixo] = cortar(area.top() + passadas);
                [de_baixo, de_cima]
            }
        })
    }
}

fn em_tela_cheia(conteudo: &AnyView) -> gpui::Div {
    div().absolute().inset_0().child(conteudo.clone())
}

impl Element for Cena {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        janela: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        self.noite = noite(cx).filter(|_| !janela.is_a11y_active());
        self.fantasma = self.noite.map(|_| {
            em_tela_cheia(&self.conteudo)
                .id("fantasma")
                .into_any_element()
        });
        let vivo = em_tela_cheia(&self.conteudo);
        self.vivo = Some(if self.noite.is_some() {
            vivo.occlude().into_any_element()
        } else {
            vivo.into_any_element()
        });
        let filhos = self.por_partes(janela, cx, |parte, janela, cx| {
            parte.request_layout(janela, cx)
        });
        let mut estilo = Style::default();
        estilo.size.width = relative(1.0).into();
        estilo.size.height = relative(1.0).into();
        (janela.request_layout(estilo, filhos, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        _area: Bounds<Pixels>,
        _pedido: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        self.por_partes(janela, cx, |parte, janela, cx| {
            parte.prepaint(janela, cx);
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        area: Bounds<Pixels>,
        _pedido: &mut (),
        _preparo: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        let agora = agora(cx);
        let mut mascaras = self
            .divisa(area, agora)
            .into_iter()
            .flatten()
            .map(|bounds| ContentMask { bounds });
        self.por_partes(janela, cx, |parte, janela, cx| {
            janela.with_content_mask(mascaras.next(), |janela| parte.paint(janela, cx));
        });
        let proxima = self.noite.and_then(|noite| {
            let depois = agora + tempo::BATIDA;
            noite.marcha.proxima(agora).or(Some(depois))
        });
        na_batida(proxima, janela, cx);
    }
}
