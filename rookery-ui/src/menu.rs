use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, Point, Render, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::camada::{Camada, Posicao, suspender};
use crate::desdobra::{Desdobra, painel, superficie};
use crate::divisor::{Divisor, TituloDeGrupo};
use crate::icone::Icone;
use crate::medida;
use crate::movimento::compasso::agora;
use crate::movimento::entrada::{Tardio, surgir};
use crate::movimento::fundo::{Fundo, Tons};
use crate::peca::{Estado, Uso, desativar};
use crate::rolagem::{BarraDeRolagem, alca_de_rolagem};
use crate::teclado::{Fechar, Sentido, vizinho};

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

struct Submenu {
    destaque: Option<usize>,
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
}

struct Saida {
    posicao: Posicao,
    entradas: Rc<[Entrada]>,
    desdobra: Desdobra,
}

pub struct Menu {
    nome: SharedString,
    entradas: Rc<[Entrada]>,
    foco: FocusHandle,
    foco_do_submenu: FocusHandle,
    aberto: Option<Aberto>,
    saindo: Option<Saida>,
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
            aberto: None,
            saindo: None,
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
        self.aberto.is_some()
    }

    pub fn abrir(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        self.abrir_na(Posicao::Abaixo, janela, cx);
    }

    pub fn abrir_em(&mut self, ponto: Point<Pixels>, janela: &mut Window, cx: &mut Context<Self>) {
        self.abrir_na(Posicao::Ponto(ponto), janela, cx);
    }

    fn abrir_na(&mut self, posicao: Posicao, janela: &mut Window, cx: &mut Context<Self>) {
        self.saindo = None;
        let antes = match self.aberto.take() {
            Some(aberto) => aberto.antes,
            None => janela.focused(cx),
        };
        self.aberto = Some(Aberto {
            posicao,
            destaque: None,
            submenu: None,
            antes,
            desdobra: Desdobra::da_mao(janela, cx),
        });
        self.foco.focus(janela, cx);
        cx.notify();
    }

    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let Some(aberto) = self.aberto.take() else {
            return;
        };
        match aberto.antes {
            Some(antes) => antes.focus(janela, cx),
            None => janela.blur(cx),
        }
        self.saindo = aberto.desdobra.recolher(cx).map(|desdobra| Saida {
            posicao: aberto.posicao,
            entradas: Rc::clone(&self.entradas),
            desdobra,
        });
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
        let Some(aberto) = &mut self.aberto else {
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
                    .map(|_| Submenu { destaque: None });
            }
            Nivel::Submenu => {
                aberto.submenu = Some(Submenu {
                    destaque: Some(indice),
                })
            }
        }
        cx.notify();
    }

    fn entradas_do_submenu(&self) -> Option<&Rc<[Entrada]>> {
        let destaque = self.aberto.as_ref()?.destaque?;
        self.entradas.get(destaque)?.item()?.filhas()
    }

    fn item_em_destaque(&self) -> Option<&ItemDeMenu> {
        let aberto = self.aberto.as_ref()?;
        match aberto.submenu.as_ref().and_then(|menu| menu.destaque) {
            Some(indice) => self.entradas_do_submenu()?.get(indice)?.item(),
            None => self.entradas.get(aberto.destaque?)?.item(),
        }
    }

    fn andar(&mut self, sentido: Sentido, cx: &mut Context<Self>) {
        let primeiras = Rc::clone(&self.entradas);
        let filhas = self.entradas_do_submenu().cloned();
        let Some(aberto) = &mut self.aberto else {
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
        if let Some(aberto) = &mut self.aberto {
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
        if let Some(aberto) = &mut self.aberto {
            aberto.submenu = Some(Submenu {
                destaque: vizinho(None, Sentido::Seguinte, filhas.len(), |indice| {
                    filhas[indice].item().is_some()
                }),
            });
            self.foco_do_submenu.focus(janela, cx);
            cx.notify();
        }
    }

    fn sair_do_submenu(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(aberto) = &mut self.aberto else {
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
        let aberto = self.aberto.as_ref()?;
        match aberto.submenu.as_ref().and_then(|menu| menu.destaque) {
            Some(indice) => Some((Nivel::Submenu, indice)),
            None => Some((Nivel::Primeiro, aberto.destaque?)),
        }
    }

    fn ir_para_letra(&mut self, letra: &str, cx: &mut Context<Self>) {
        let primeiras = Rc::clone(&self.entradas);
        let Some(aberto) = &mut self.aberto else {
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
        let limite = janela.viewport_size().height - px(2.0 * espaco::E8);
        let desdobra = match nivel {
            Nivel::Primeiro => self.desdobra(),
            Nivel::Submenu => Desdobra::pronta(),
        };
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
            .min_w(px(medida::FLUTUANTE_MINIMA))
            .max_w(px(medida::FLUTUANTE_MAXIMA))
            .max_h(limite)
            .on_key_down(cx.listener(Self::teclar))
            .on_action(cx.listener(Self::ao_fechar))
            .child(Rolavel::novo("itens", mostradas))
    }

    fn desdobra(&self) -> Desdobra {
        self.aberto
            .as_ref()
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
        .child(surgir(self.conteudo(item, destaque, cx), andado))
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
        let destaque = self.aberto.as_ref()?.submenu.as_ref()?.destaque;
        let pai = self.entradas.get(self.aberto.as_ref()?.destaque?)?.item()?;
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

    fn lista_que_sai(&self, saida: &Saida, janela: &Window, cx: &App) -> Div {
        let desdobra = saida.desdobra;
        let agora = agora(cx);
        let limite = janela.viewport_size().height - px(2.0 * espaco::E8);
        let mostradas: Vec<AnyElement> = saida
            .entradas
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
                    Entrada::Item(item) => self.linha_que_sai(item, andado, cx).into_any_element(),
                }
            })
            .collect();
        painel(desdobra, cx)
            .min_w(px(medida::FLUTUANTE_MINIMA))
            .max_w(px(medida::FLUTUANTE_MAXIMA))
            .max_h(limite)
            .child(Rolavel::novo("itens", mostradas))
    }

    fn linha_que_sai(&self, item: &ItemDeMenu, andado: f32, cx: &App) -> Div {
        com_estilo(div(), texto::CORPO_MEDIO)
            .flex()
            .flex_none()
            .items_center()
            .h(px(altura::CONTROLE))
            .pl(px(espaco::E4))
            .pr(px(espaco::E8))
            .text_color(tinta(cx.tema().texto.forte))
            .child(surgir(self.conteudo(item, Estado::Comum, cx), andado))
    }

    fn conteudo(&self, item: &ItemDeMenu, destaque: Estado, cx: &App) -> Div {
        let tema = cx.tema();
        let cor = match item.natureza {
            Natureza::Comum => tema.texto.forte,
            Natureza::Apagar => tema.sinal.erro,
        };
        let cor_do_atalho = match destaque {
            Estado::Ativo => tema.texto.medio,
            Estado::Comum => tema.texto.fraco,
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
            .gap(px(espaco::E4))
            .children(icone.map(|icone| icone.desenhar(cor)))
            .when(reserva_lugar, |linha| {
                linha.child(div().flex_none().size(px(altura::ICONE)))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(tinta(cor))
                    .child(item.rotulo.clone()),
            )
            .children(item.atalho.clone().map(|atalho| {
                com_estilo(div(), texto::ROTULO_PEQUENO)
                    .flex_none()
                    .pl(px(espaco::E12))
                    .text_color(tinta(cor_do_atalho))
                    .child(atalho)
            }))
            .when(item.filhas().is_some(), |linha| {
                linha.child(Icone::Direita.desenhar(cor_do_atalho))
            })
    }
}

#[derive(IntoElement)]
pub(crate) struct Rolavel {
    id: &'static str,
    linhas: Vec<AnyElement>,
}

impl Rolavel {
    pub fn novo(id: &'static str, linhas: Vec<AnyElement>) -> Self {
        Self { id, linhas }
    }
}

impl RenderOnce for Rolavel {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let alca = alca_de_rolagem(self.id.into(), janela, cx);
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
            .child(BarraDeRolagem::da_alca("rolagem", &alca))
    }
}

pub(crate) fn comeca_com(rotulo: &str, letra: &str) -> bool {
    letra.chars().count() == 1 && rotulo.to_lowercase().starts_with(&letra.to_lowercase())
}

pub(crate) fn linha_da_lista(
    id: impl Into<gpui::ElementId>,
    papel: Role,
    nome: SharedString,
    destaque: Estado,
    cx: &App,
) -> Stateful<Div> {
    let tema = cx.tema();
    let fundo = Fundo::novo(
        "fundo".into(),
        raio::CONTROLE,
        Tons {
            repouso: None,
            hover: Some(tema.fundo.controle),
            bicada: Some(tema.fundo.controle_hover),
        },
    );
    com_estilo(div(), texto::CORPO_MEDIO)
        .id(id)
        .role(papel)
        .aria_label(nome)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(altura::CONTROLE))
        .pl(px(espaco::E4))
        .pr(px(espaco::E8))
        .text_color(tinta(tema.texto.forte))
        .child(fundo.aceso(destaque == Estado::Ativo))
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
        if self
            .saindo
            .as_ref()
            .is_some_and(|saida| saida.desdobra.acabou(agora(cx)))
        {
            self.saindo = None;
        }
        if let Some(saida) = &self.saindo {
            let lista = self.lista_que_sai(saida, janela, cx);
            return raiz.child(suspender(lista, saida.posicao, Camada::Menu));
        }
        let Some(aberto) = &self.aberto else {
            return raiz.invisible();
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
    use std::cell::Cell;

    use gpui::{TestAppContext, VisualTestContext};
    use rookery_tokens::{Marca, Modo};

    use super::*;
    use crate::{Movimento, trocar_movimento};

    fn menu_de_teste(
        cx: &mut TestAppContext,
    ) -> (Entity<Menu>, Rc<Cell<u32>>, &mut VisualTestContext) {
        cx.update(|cx| {
            crate::iniciar(cx, Marca::NEUTRA, Modo::Claro).expect("as fontes vêm no pacote");
            trocar_movimento(cx, Movimento::Completo);
        });
        let escolhas = Rc::new(Cell::new(0));
        let contagem = Rc::clone(&escolhas);
        let (menu, cx) = cx.add_window_view(|_, cx| {
            Menu::novo(
                "Teste",
                [
                    Entrada::from(ItemDeMenu::novo("Um").ao_escolher(move |_, _| {
                        contagem.set(contagem.get() + 1);
                    })),
                    Entrada::from(
                        ItemDeMenu::novo("Dois")
                            .submenu([Entrada::from(ItemDeMenu::novo("Filho"))]),
                    ),
                ],
                cx,
            )
        });
        (menu, escolhas, cx)
    }

    #[gpui::test]
    fn fechar_tira_o_menu_na_hora_e_deixa_a_saida_desenhando(cx: &mut TestAppContext) {
        let (menu, _, cx) = menu_de_teste(cx);
        menu.update_in(cx, |menu, janela, cx| menu.abrir(janela, cx));
        menu.update_in(cx, |menu, janela, cx| menu.fechar(janela, cx));
        menu.read_with(cx, |menu, _| {
            assert!(!menu.aberto());
            assert!(menu.saindo.is_some());
        });
    }

    #[gpui::test]
    fn a_acao_escolhida_roda_com_o_menu_ja_fechado(cx: &mut TestAppContext) {
        let (menu, escolhas, cx) = menu_de_teste(cx);
        menu.update_in(cx, |menu, janela, cx| menu.abrir(janela, cx));
        menu.update_in(cx, |menu, janela, cx| {
            menu.escolher(Nivel::Primeiro, 0, janela, cx)
        });
        menu.read_with(cx, |menu, _| assert!(!menu.aberto()));
        cx.run_until_parked();
        assert_eq!(escolhas.get(), 1);
    }

    #[gpui::test]
    fn abrir_durante_a_saida_comeca_a_abertura_normal(cx: &mut TestAppContext) {
        let (menu, _, cx) = menu_de_teste(cx);
        menu.update_in(cx, |menu, janela, cx| menu.abrir(janela, cx));
        menu.update_in(cx, |menu, janela, cx| menu.fechar(janela, cx));
        menu.update_in(cx, |menu, janela, cx| menu.abrir(janela, cx));
        menu.read_with(cx, |menu, _| {
            assert!(menu.aberto());
            assert!(menu.saindo.is_none());
        });
    }

    #[gpui::test]
    fn submenu_aberto_some_junto_com_o_menu(cx: &mut TestAppContext) {
        let (menu, _, cx) = menu_de_teste(cx);
        menu.update_in(cx, |menu, janela, cx| menu.abrir(janela, cx));
        menu.update(cx, |menu, cx| menu.destacar(Nivel::Primeiro, 1, cx));
        menu.update_in(cx, |menu, janela, cx| menu.entrar_no_submenu(janela, cx));
        menu.read_with(cx, |menu, _| {
            assert!(
                menu.aberto
                    .as_ref()
                    .is_some_and(|aberto| aberto.submenu.is_some())
            );
        });
        menu.update_in(cx, |menu, janela, cx| menu.fechar(janela, cx));
        menu.read_with(cx, |menu, _| {
            assert!(!menu.aberto());
            assert_eq!(
                menu.saindo.as_ref().map(|saida| saida.entradas.len()),
                Some(2)
            );
        });
    }

    #[gpui::test]
    fn com_movimento_reduzido_a_saida_nao_existe(cx: &mut TestAppContext) {
        let (menu, _, cx) = menu_de_teste(cx);
        cx.update(|_, cx| trocar_movimento(cx, Movimento::Reduzido));
        menu.update_in(cx, |menu, janela, cx| menu.abrir(janela, cx));
        menu.update_in(cx, |menu, janela, cx| menu.fechar(janela, cx));
        menu.read_with(cx, |menu, _| {
            assert!(!menu.aberto());
            assert!(menu.saindo.is_none());
        });
    }
}
