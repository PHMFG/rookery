mod leaving;

use std::mem;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Point, Render, RenderOnce, Role,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
    px,
};
use rookery_tokens::{Color, height, radius, space, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::{Estado, Uso, desativar};
use crate::divider::{Divisor, TituloDeGrupo};
use crate::icon::Icone;
use crate::keyboard::{Fechar, Sentido, vizinho};
use crate::layer::{Camada, Posicao, suspender};
use crate::motion::background::{Fundo, Tons};
use crate::motion::clip::Recorte;
use crate::motion::clock::agora;
use crate::motion::entrance::{Tardio, surgir};
use crate::scroll_bar::{BarraDeRolagem, alca_de_rolagem};
use crate::size;
use crate::unfold::{Desdobra, superficie};

use leaving::{Lista, LugarNaTela, Saida};

type Acao = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Natureza {
    #[default]
    Comum,
    Apagar,
}

#[derive(Clone)]
enum Efeito {
    Nada,
    Agir(Acao),
    Abrir(Rc<[Entrada]>),
}

#[derive(Clone)]
pub struct ItemDeMenu {
    rotulo: SharedString,
    icone: Option<Icone>,
    atalho: Option<SharedString>,
    natureza: Natureza,
    marca: Option<Estado>,
    uso: Uso,
    efeito: Efeito,
}

#[derive(Clone)]
pub enum Entrada {
    Item(ItemDeMenu),
    Grupo(SharedString),
    Divisor,
}

impl From<ItemDeMenu> for Entrada {
    fn from(item: ItemDeMenu) -> Self {
        Self::Item(item)
    }
}

impl Entrada {
    fn item(&self) -> Option<&ItemDeMenu> {
        match self {
            Self::Item(item) if item.uso.livre() => Some(item),
            Self::Item(_) | Self::Grupo(_) | Self::Divisor => None,
        }
    }
}

impl ItemDeMenu {
    pub fn novo(rotulo: impl Into<SharedString>) -> Self {
        Self {
            rotulo: rotulo.into(),
            icone: None,
            atalho: None,
            natureza: Natureza::Comum,
            marca: None,
            uso: Uso::Livre,
            efeito: Efeito::Nada,
        }
    }

    pub fn icone(mut self, icone: Icone) -> Self {
        self.icone = Some(icone);
        self
    }

    pub fn atalho(mut self, atalho: impl Into<SharedString>) -> Self {
        self.atalho = Some(atalho.into());
        self
    }

    pub fn natureza(mut self, natureza: Natureza) -> Self {
        self.natureza = natureza;
        self
    }

    pub fn marcado(mut self, estado: Estado) -> Self {
        self.marca = Some(estado);
        self
    }

    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn ao_escolher(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.efeito = Efeito::Agir(Rc::new(acao));
        self
    }

    pub fn submenu(mut self, entradas: impl IntoIterator<Item = Entrada>) -> Self {
        self.efeito = Efeito::Abrir(entradas.into_iter().collect());
        self
    }

    fn filhas(&self) -> Option<&Rc<[Entrada]>> {
        match &self.efeito {
            Efeito::Abrir(entradas) => Some(entradas),
            Efeito::Nada | Efeito::Agir(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nivel {
    Primeiro,
    Submenu,
}

#[derive(Default)]
struct Submenu {
    destaque: Option<usize>,
    lugar: LugarNaTela,
}

struct Linha {
    nivel: Nivel,
    indice: usize,
    destaque: Estado,
    andado: f32,
}

struct Aberto {
    posicao: Posicao,
    destaque: Option<usize>,
    submenu: Option<Submenu>,
    antes: Option<FocusHandle>,
    desdobra: Desdobra,
    lugar: LugarNaTela,
}

#[derive(Default)]
enum Fase {
    #[default]
    Fechado,
    Aberto(Aberto),
    Saindo(Saida),
}

impl Fase {
    fn aberto(&self) -> Option<&Aberto> {
        match self {
            Self::Aberto(aberto) => Some(aberto),
            Self::Fechado | Self::Saindo(_) => None,
        }
    }

    fn aberto_mut(&mut self) -> Option<&mut Aberto> {
        match self {
            Self::Aberto(aberto) => Some(aberto),
            Self::Fechado | Self::Saindo(_) => None,
        }
    }
}

pub struct Menu {
    nome: SharedString,
    entradas: Rc<[Entrada]>,
    foco: FocusHandle,
    foco_do_submenu: FocusHandle,
    fase: Fase,
}

impl Focusable for Menu {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Menu {
    pub fn novo(
        nome: impl Into<SharedString>,
        entradas: impl IntoIterator<Item = Entrada>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            nome: nome.into(),
            entradas: entradas.into_iter().collect(),
            foco: cx.focus_handle(),
            foco_do_submenu: cx.focus_handle(),
            fase: Fase::Fechado,
        }
    }

    pub fn trocar_entradas(
        &mut self,
        entradas: impl IntoIterator<Item = Entrada>,
        cx: &mut Context<Self>,
    ) {
        self.repor(entradas);
        cx.notify();
    }

    pub(crate) fn repor(&mut self, entradas: impl IntoIterator<Item = Entrada>) {
        self.entradas = entradas.into_iter().collect();
    }

    pub fn aberto(&self) -> bool {
        self.fase.aberto().is_some()
    }

    pub fn abrir(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.abrir_na(Posicao::Abaixo, janela, cx);
    }

    pub fn abrir_em(&mut self, ponto: Point<Pixels>, janela: &mut Window, cx: &mut Context<Self>) {
        self.abrir_na(Posicao::Ponto(ponto), janela, cx);
    }

    fn abrir_na(&mut self, posicao: Posicao, janela: &mut Window, cx: &mut Context<Self>) {
        let antes = match mem::take(&mut self.fase) {
            Fase::Aberto(aberto) => aberto.antes,
            Fase::Fechado | Fase::Saindo(_) => janela.focused(cx),
        };
        self.fase = Fase::Aberto(Aberto {
            posicao,
            destaque: None,
            submenu: None,
            antes,
            desdobra: Desdobra::da_mao(janela, cx),
            lugar: LugarNaTela::default(),
        });
        self.foco.focus(janela, cx);
        cx.notify();
    }

    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if !self.aberto() {
            return;
        }
        let filhas = self.entradas_do_submenu().cloned();
        let Fase::Aberto(aberto) = mem::take(&mut self.fase) else {
            return;
        };
        let submenu = aberto.submenu.zip(filhas).map(|(submenu, entradas)| Lista {
            entradas,
            destaque: submenu.destaque,
            desdobra: Desdobra::pronta(),
            lugar: submenu.lugar,
        });
        let primeira = Lista {
            entradas: Rc::clone(&self.entradas),
            destaque: aberto.destaque,
            desdobra: aberto.desdobra,
            lugar: aberto.lugar,
        };
        self.fase = Saida::nova(primeira, submenu, cx).map_or(Fase::Fechado, Fase::Saindo);
        match aberto.antes {
            Some(antes) => antes.focus(janela, cx),
            None => janela.blur(cx),
        }
        cx.notify();
    }

    pub fn alternador(
        menu: &Entity<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let menu = menu.clone();
        move |clique, janela, cx| {
            menu.update(cx, |menu, cx| {
                if menu.aberto() {
                    menu.fechar(janela, cx);
                } else {
                    menu.abrir(janela, cx);
                    if clique.is_keyboard() {
                        menu.andar(Sentido::Seguinte, cx);
                    }
                }
            });
        }
    }

    fn escolher(
        &mut self,
        nivel: Nivel,
        indice: usize,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.destacar(nivel, indice, cx);
        let Some(item) = self.item_em_destaque() else {
            return;
        };
        match item.efeito.clone() {
            Efeito::Abrir(_) => self.entrar_no_submenu(janela, cx),
            Efeito::Agir(acao) => {
                self.fechar(janela, cx);
                janela.defer(cx, move |janela, cx| acao(janela, cx));
            }
            Efeito::Nada => self.fechar(janela, cx),
        }
    }

    fn destacar(&mut self, nivel: Nivel, indice: usize, cx: &mut Context<Self>) {
        let entradas = Rc::clone(&self.entradas);
        let Some(aberto) = self.fase.aberto_mut() else {
            return;
        };
        match nivel {
            Nivel::Primeiro if aberto.destaque == Some(indice) && aberto.submenu.is_some() => {}
            Nivel::Primeiro => {
                aberto.destaque = Some(indice);
                aberto.submenu = entradas
                    .get(indice)
                    .and_then(Entrada::item)
                    .and_then(ItemDeMenu::filhas)
                    .map(|_| Submenu::default());
            }
            Nivel::Submenu => {
                aberto.submenu.get_or_insert_default().destaque = Some(indice);
            }
        }
        cx.notify();
    }

    fn entradas_do_submenu(&self) -> Option<&Rc<[Entrada]>> {
        let destaque = self.fase.aberto()?.destaque?;
        self.entradas.get(destaque)?.item()?.filhas()
    }

    fn item_em_destaque(&self) -> Option<&ItemDeMenu> {
        let aberto = self.fase.aberto()?;
        match aberto.submenu.as_ref().and_then(|menu| menu.destaque) {
            Some(indice) => self.entradas_do_submenu()?.get(indice)?.item(),
            None => self.entradas.get(aberto.destaque?)?.item(),
        }
    }

    fn andar(&mut self, sentido: Sentido, cx: &mut Context<Self>) {
        let primeiras = Rc::clone(&self.entradas);
        let filhas = self.entradas_do_submenu().cloned();
        let Some(aberto) = self.fase.aberto_mut() else {
            return;
        };
        let seguinte = |entradas: &[Entrada], atual| {
            vizinho(atual, sentido, entradas.len(), |indice| {
                entradas[indice].item().is_some()
            })
        };
        match (&mut aberto.submenu, filhas) {
            (Some(submenu), Some(filhas)) if submenu.destaque.is_some() => {
                submenu.destaque = seguinte(&filhas, submenu.destaque);
            }
            _ => {
                aberto.destaque = seguinte(&primeiras, aberto.destaque);
                aberto.submenu = None;
            }
        }
        cx.notify();
    }

    fn ir_para_a_ponta(&mut self, sentido: Sentido, cx: &mut Context<Self>) {
        if let Some(aberto) = self.fase.aberto_mut() {
            match &mut aberto.submenu {
                Some(submenu) if submenu.destaque.is_some() => return,
                _ => aberto.destaque = None,
            }
        }
        self.andar(sentido, cx);
    }

    fn entrar_no_submenu(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(filhas) = self.entradas_do_submenu().cloned() else {
            return;
        };
        if let Some(aberto) = self.fase.aberto_mut() {
            aberto.submenu.get_or_insert_default().destaque =
                vizinho(None, Sentido::Seguinte, filhas.len(), |indice| {
                    filhas[indice].item().is_some()
                });
            self.foco_do_submenu.focus(janela, cx);
            cx.notify();
        }
    }

    fn sair_do_submenu(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(aberto) = self.fase.aberto_mut() else {
            return false;
        };
        let estava_dentro = aberto
            .submenu
            .take()
            .is_some_and(|submenu| submenu.destaque.is_some());
        if estava_dentro {
            self.foco.focus(janela, cx);
            cx.notify();
        }
        estava_dentro
    }

    fn ao_fechar(&mut self, _: &Fechar, janela: &mut Window, cx: &mut Context<Self>) {
        if !self.sair_do_submenu(janela, cx) {
            self.fechar(janela, cx);
        }
    }

    fn teclar(&mut self, evento: &KeyDownEvent, janela: &mut Window, cx: &mut Context<Self>) {
        let teclas = &evento.keystroke;
        if teclas.modifiers.modified() {
            return;
        }
        match teclas.key.as_str() {
            "down" => self.andar(Sentido::Seguinte, cx),
            "up" => self.andar(Sentido::Anterior, cx),
            "home" => self.ir_para_a_ponta(Sentido::Seguinte, cx),
            "end" => self.ir_para_a_ponta(Sentido::Anterior, cx),
            "right" => self.entrar_no_submenu(janela, cx),
            "left" => {
                self.sair_do_submenu(janela, cx);
            }
            "enter" | "space" => {
                if let Some((nivel, indice)) = self.lugar_do_destaque() {
                    self.escolher(nivel, indice, janela, cx);
                }
            }
            letra => self.ir_para_letra(letra, cx),
        }
        cx.stop_propagation();
    }

    fn lugar_do_destaque(&self) -> Option<(Nivel, usize)> {
        let aberto = self.fase.aberto()?;
        match aberto.submenu.as_ref().and_then(|menu| menu.destaque) {
            Some(indice) => Some((Nivel::Submenu, indice)),
            None => Some((Nivel::Primeiro, aberto.destaque?)),
        }
    }

    fn ir_para_letra(&mut self, letra: &str, cx: &mut Context<Self>) {
        let primeiras = Rc::clone(&self.entradas);
        let Some(aberto) = self.fase.aberto_mut() else {
            return;
        };
        if aberto
            .submenu
            .as_ref()
            .is_some_and(|menu| menu.destaque.is_some())
        {
            return;
        }
        let achado = vizinho(
            aberto.destaque,
            Sentido::Seguinte,
            primeiras.len(),
            |indice| {
                primeiras[indice]
                    .item()
                    .is_some_and(|item| comeca_com(&item.rotulo, letra))
            },
        );
        if achado.is_some() {
            aberto.destaque = achado;
            aberto.submenu = None;
            cx.notify();
        }
    }

    fn lista(
        &self,
        nivel: Nivel,
        nome: SharedString,
        entradas: &[Entrada],
        destaque: Option<usize>,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let foco = match nivel {
            Nivel::Primeiro => &self.foco,
            Nivel::Submenu => &self.foco_do_submenu,
        };
        let limite = janela.viewport_size().height - px(2.0 * space::S8);
        let desdobra = match nivel {
            Nivel::Primeiro => self.desdobra(),
            Nivel::Submenu => Desdobra::pronta(),
        };
        let lugar = self.lugar(nivel).unwrap_or_default();
        desdobra.acompanhar(entradas.len(), janela, cx);
        let agora = agora(cx);
        let mostradas: Vec<AnyElement> = entradas
            .iter()
            .enumerate()
            .map(|(indice, entrada)| {
                let andado = desdobra.chegada_da_linha(indice, agora);
                match entrada {
                    Entrada::Divisor => Tardio::novo(Divisor, andado > 0.0).into_any_element(),
                    Entrada::Grupo(nome) => {
                        surgir(div().child(TituloDeGrupo::novo(nome.clone())), andado)
                            .into_any_element()
                    }
                    Entrada::Item(item) => {
                        let destaque = Estado::from(destaque == Some(indice));
                        let linha = Linha {
                            nivel,
                            indice,
                            destaque,
                            andado,
                        };
                        self.linha(linha, item, janela, cx).into_any_element()
                    }
                }
            })
            .collect();
        superficie(desdobra, cx)
            .id(match nivel {
                Nivel::Primeiro => "menu",
                Nivel::Submenu => "submenu",
            })
            .role(Role::Menu)
            .aria_label(nome)
            .track_focus(foco)
            .min_w(px(size::FLUTUANTE_MINIMA))
            .max_w(px(size::FLUTUANTE_MAXIMA))
            .max_h(limite)
            .on_key_down(cx.listener(Self::teclar))
            .on_action(cx.listener(Self::ao_fechar))
            .child(lugar.marcar())
            .child(Rolavel::novo("itens", mostradas).com_alca(&lugar.rolagem))
    }

    fn lugar(&self, nivel: Nivel) -> Option<LugarNaTela> {
        let aberto = self.fase.aberto()?;
        match nivel {
            Nivel::Primeiro => Some(aberto.lugar.clone()),
            Nivel::Submenu => Some(aberto.submenu.as_ref()?.lugar.clone()),
        }
    }

    fn desdobra(&self) -> Desdobra {
        self.fase
            .aberto()
            .map_or(Desdobra::pronta(), |aberto| aberto.desdobra)
    }

    fn linha(
        &self,
        linha: Linha,
        item: &ItemDeMenu,
        janela: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Linha {
            nivel,
            indice,
            destaque,
            andado,
        } = linha;
        let submenu = match (nivel, destaque) {
            (Nivel::Primeiro, Estado::Ativo) => self.submenu_aberto(janela, cx),
            _ => None,
        };
        let linha = linha_da_lista(
            ("item", indice),
            Role::MenuItem,
            item.rotulo.clone(),
            destaque,
            cx,
        )
        .when_some(item.atalho.clone(), |linha, atalho| {
            linha.aria_keyshortcuts(atalho)
        })
        .when_some(item.marca, |linha, marca| {
            linha.aria_toggled(match marca {
                Estado::Ativo => Toggled::True,
                Estado::Comum => Toggled::False,
            })
        })
        .when(item.filhas().is_some(), |linha| {
            linha.aria_expanded(submenu.is_some())
        })
        .child(surgir(
            Self::conteudo(item, destaque, &Recorte::inteiro(), cx),
            andado,
        ))
        .children(submenu);
        match &item.uso {
            Uso::Desativado(motivo) => desativar(linha, motivo.clone()),
            Uso::Livre => linha
                .on_mouse_move(cx.listener(move |menu, _, _, cx| {
                    menu.destacar(nivel, indice, cx);
                }))
                .on_click(cx.listener(move |menu, _, janela, cx| {
                    menu.escolher(nivel, indice, janela, cx);
                })),
        }
    }

    fn submenu_aberto(&self, janela: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let destaque = self.fase.aberto()?.submenu.as_ref()?.destaque;
        let pai = self.entradas.get(self.fase.aberto()?.destaque?)?.item()?;
        let filhas = Rc::clone(pai.filhas()?);
        let lista = self.lista(
            Nivel::Submenu,
            pai.rotulo.clone(),
            &filhas,
            destaque,
            janela,
            cx,
        );
        Some(suspender(lista, Posicao::AoLado, Camada::Menu).into_any_element())
    }

    fn conteudo(item: &ItemDeMenu, destaque: Estado, recorte: &Recorte, cx: &App) -> Div {
        let tema = cx.tema();
        let cor = match item.natureza {
            Natureza::Comum => tema.text.strong,
            Natureza::Apagar => tema.signal.error,
        };
        let cor_do_atalho = match destaque {
            Estado::Ativo => tema.text.medium,
            Estado::Comum => tema.text.weak,
        };
        let icone = match item.marca {
            Some(Estado::Ativo) => Some(Icone::Certo),
            Some(Estado::Comum) | None => item.icone,
        };
        let reserva_lugar = item.marca.is_some() && icone.is_none();
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(space::S4))
            .children(icone.map(|icone| recorte.em(icone.desenhar(cor))))
            .when(reserva_lugar, |linha| {
                linha.child(div().flex_none().size(px(height::ICON)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(tinta(cor))
                    .child(recorte.em(item.rotulo.clone())),
            )
            .children(item.atalho.clone().map(|atalho| {
                com_estilo(div(), text::LABEL_SMALL)
                    .flex_none()
                    .pl(px(space::S12))
                    .text_color(tinta(cor_do_atalho))
                    .child(recorte.em(atalho))
            }))
            .when(item.filhas().is_some(), |linha| {
                linha.child(recorte.em(Icone::Direita.desenhar(cor_do_atalho)))
            })
    }
}

#[derive(IntoElement)]
pub(crate) struct Rolavel {
    id: &'static str,
    linhas: Vec<AnyElement>,
    alca: Option<ScrollHandle>,
    mudo: bool,
}

impl Rolavel {
    pub fn novo(id: &'static str, linhas: Vec<AnyElement>) -> Self {
        Self {
            id,
            linhas,
            alca: None,
            mudo: false,
        }
    }

    pub fn com_alca(mut self, alca: &ScrollHandle) -> Self {
        self.alca = Some(alca.clone());
        self
    }

    pub fn mudo(mut self) -> Self {
        self.mudo = true;
        self
    }
}

impl RenderOnce for Rolavel {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let alca = self
            .alca
            .unwrap_or_else(|| alca_de_rolagem(self.id.into(), janela, cx));
        let barra = BarraDeRolagem::da_alca("rolagem", &alca);
        div()
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .id(self.id)
                    .track_scroll(&alca)
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.linhas),
            )
            .child(if self.mudo { barra.muda() } else { barra })
    }
}

pub(crate) fn comeca_com(rotulo: &str, letra: &str) -> bool {
    letra.chars().count() == 1 && rotulo.to_lowercase().starts_with(&letra.to_lowercase())
}

fn lugar_da_linha(cx: &App) -> Div {
    com_estilo(div(), text::BODY_MEDIUM)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(height::CONTROL))
        .pl(px(space::S4))
        .pr(px(space::S8))
        .text_color(tinta(cx.tema().text.strong))
}

fn tom_do_destaque(cx: &App) -> Color {
    cx.tema().background.control_hover
}

pub(crate) fn linha_muda(
    id: impl Into<gpui::ElementId>,
    destaque: Estado,
    cx: &App,
) -> Stateful<Div> {
    let tema = cx.tema();
    let fundo = Fundo::novo(
        "fundo".into(),
        radius::CONTROL,
        Tons {
            repouso: None,
            hover: Some(tom_do_destaque(cx)),
            bicada: Some(tema.background.control),
        },
    );
    lugar_da_linha(cx)
        .id(id)
        .child(fundo.aceso(destaque == Estado::Ativo))
}

pub(crate) fn linha_da_lista(
    id: impl Into<gpui::ElementId>,
    papel: Role,
    nome: SharedString,
    destaque: Estado,
    cx: &App,
) -> Stateful<Div> {
    linha_muda(id, destaque, cx)
        .role(papel)
        .aria_label(nome)
        .when(destaque == Estado::Ativo, |linha| {
            linha.aria_active_descendant()
        })
}

pub(crate) fn cortina(
    camada: Camada,
    ao_apertar: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let ao_apertar = Rc::new(ao_apertar);
    let cortina = [MouseButton::Left, MouseButton::Right].into_iter().fold(
        div().size_full().occlude(),
        |cortina, botao| {
            let ao_apertar = Rc::clone(&ao_apertar);
            cortina.on_mouse_down(botao, move |_, janela, cx| {
                janela.prevent_default();
                ao_apertar(janela, cx);
            })
        },
    );
    suspender(cortina, Posicao::JanelaInteira, camada)
}

impl Render for Menu {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let raiz = div().absolute().inset_0();
        if matches!(&self.fase, Fase::Saindo(saida) if saida.acabou(agora(cx))) {
            self.fase = Fase::Fechado;
        }
        let aberto = match &self.fase {
            Fase::Fechado => return raiz.invisible(),
            Fase::Saindo(saida) => return raiz.children(saida.desenhar(cx)),
            Fase::Aberto(aberto) => aberto,
        };
        let entradas = Rc::clone(&self.entradas);
        let lista = self.lista(
            Nivel::Primeiro,
            self.nome.clone(),
            &entradas,
            aberto.destaque,
            janela,
            cx,
        );
        let menu = cx.entity();
        raiz.child(cortina(Camada::Menu, move |janela, cx| {
            menu.update(cx, |menu, cx| menu.fechar(janela, cx));
        }))
        .child(suspender(lista, aberto.posicao, Camada::Menu))
    }
}

#[derive(IntoElement)]
pub struct ComMenu {
    gatilho: AnyElement,
    menu: Entity<Menu>,
}

impl ComMenu {
    pub fn novo(gatilho: impl IntoElement, menu: &Entity<Menu>) -> Self {
        Self {
            gatilho: gatilho.into_any_element(),
            menu: menu.clone(),
        }
    }
}

impl RenderOnce for ComMenu {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .relative()
            .flex_none()
            .child(self.gatilho)
            .child(self.menu)
    }
}

#[cfg(test)]
mod testes {
    use gpui::TestAppContext;
    use rookery_tokens::{Brand, ColorMode};

    use super::*;

    #[gpui::test]
    fn o_destaque_se_ve_e_o_texto_se_le_nos_dois_modos(cx: &mut TestAppContext) {
        for modo in [ColorMode::Light, ColorMode::Dark] {
            cx.update(|cx| {
                crate::iniciar(cx, Brand::NEUTRAL, modo).expect("as fontes vêm no pacote");
                let (tema, tom) = (cx.tema(), tom_do_destaque(cx));
                assert!(tom.contrast(tema.background.floating) > 1.25);
                for texto in [tema.text.strong, tema.text.medium, tema.signal.error] {
                    assert!(texto.contrast(tom) >= 4.5);
                }
            });
        }
    }
}
