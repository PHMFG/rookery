mod actions;
mod announcements;
mod arrangement;
mod columns;
mod gestures;
mod marquee;
mod motions;
mod painting;
mod preload;
mod stack;
mod transitions;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, MouseButton, ParentElement, Pixels, Point, Render, Role, SharedString,
    Size, StatefulInteractiveElement, Styled, Task, Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, space};

pub use arrangement::{Legenda, Vista};
pub use columns::ColunaDaLista;

use crate::appearance::ComTema;
use crate::control::foco_visivel;
use crate::editor::EscolherTudo;
use crate::image::{self, Miniatura};
use crate::motion::clock::{agora, na_batida, no_proximo_quadro, parado};
use crate::motion::playback::Marcha;
use crate::placeholder_card::GradeEmEspera;
use crate::preview::Foto;
use crate::scroll_bar::{BarraDeRolagem, Rolagem};
use crate::selection::{Escolha, Selecao};
use crate::tile_layout::Lugar;

use actions::{Acoes, DonoDaAcao, camada_de_acoes, so_o_selo};
use announcements::{Falados, falar, ouvir_cliques};
use arrangement::{Arranjo, MARGEM, Olhar, Posto};
use columns::cabecalho;
use gestures::{Apertado, ouvir_laco};
use marquee::Laco;
use motions::{Chegadas, Despedida, Mudanca};
use painting::{
    Dizeres, Marca, Pintura, escrever, formato, pintar_item, pintar_laco, riscar_embaixo,
};
use preload::Preparo;
use transitions::Sobras;

const CONTEXTO: &str = "Mosaico";
const COLUNA_INICIAL: f32 = 180.0;
const COLUNA_MINIMA: f32 = 120.0;
const COLUNA_MAXIMA: f32 = 320.0;
const ABERTURAS_POR_VEZ: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub largura: f32,
    pub altura: f32,
    pub cor: Color,
}

pub trait Acervo: Send + Sync + 'static {
    fn total(&self) -> usize;
    fn quadro(&self, indice: usize) -> Quadro;
    fn miniatura(&self, indice: usize) -> Option<Vec<u8>>;

    fn nome(&self, indice: usize) -> String {
        format!("Item {}", indice + 1)
    }

    fn formato(&self, _indice: usize) -> String {
        String::new()
    }

    fn selo(&self, _indice: usize) -> Option<String> {
        None
    }

    fn dado(&self, _indice: usize, _coluna: usize) -> String {
        String::new()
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

#[derive(Clone, Copy, Debug, PartialEq)]
struct Visto {
    indice: usize,
    foto: Bounds<Pixels>,
    item: Bounds<Pixels>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ancora {
    indice: usize,
    andado: f64,
}

struct Tela {
    pinturas: Vec<Pintura>,
    laco: Option<Bounds<Pixels>>,
}

pub struct Mosaico {
    acervo: Arc<dyn Acervo>,
    lista: usize,
    arranjo: Option<Arranjo>,
    vista: Vista,
    legenda: Legenda,
    colunas: Vec<ColunaDaLista>,
    ancora: Option<Ancora>,
    imagens: HashMap<usize, Imagem>,
    sobras: Option<Sobras>,
    a_soltar: Vec<Miniatura>,
    vistos: Vec<Visto>,
    chegadas: Chegadas,
    preparo: Preparo,
    repouso: Task<()>,
    pousos: HashMap<usize, Marcha>,
    mudanca: Option<Mudanca>,
    despedida: Option<Despedida>,
    laco: Option<Laco>,
    espera: Option<SharedString>,
    fila: VecDeque<usize>,
    coluna_minima: f32,
    canto: Point<Pixels>,
    area: Bounds<Pixels>,
    altura_da_janela: f64,
    rolagem: f64,
    contagem: Contagem,
    primeiro_visivel: Option<usize>,
    escolha: Escolha,
    apertado: Option<Apertado>,
    caminhos: Option<Caminhos>,
    acoes: Option<Acoes>,
    mouse: Option<Point<Pixels>>,
    em_destaque: Option<usize>,
    foco: FocusHandle,
    foco_das_acoes: FocusHandle,
    foco_da_acao: Option<FocusHandle>,
    em_acao: bool,
    primeiro_clique: Option<DonoDaAcao>,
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
            lista: 0,
            arranjo: None,
            vista: Vista::default(),
            legenda: Legenda::default(),
            colunas: Vec::new(),
            ancora: None,
            imagens: HashMap::new(),
            sobras: None,
            a_soltar: Vec::new(),
            vistos: Vec::new(),
            chegadas: Chegadas::default(),
            preparo: Preparo::default(),
            repouso: Task::ready(()),
            pousos: HashMap::new(),
            mudanca: None,
            despedida: None,
            laco: None,
            espera: None,
            fila: VecDeque::new(),
            coluna_minima: COLUNA_INICIAL,
            canto: Point::default(),
            area: Bounds::default(),
            altura_da_janela: 0.0,
            rolagem: 0.0,
            contagem: Contagem::default(),
            primeiro_visivel: None,
            escolha: Escolha::default(),
            apertado: None,
            caminhos: None,
            acoes: None,
            mouse: None,
            em_destaque: None,
            foco: cx.focus_handle().tab_stop(true),
            foco_das_acoes: cx.focus_handle(),
            foco_da_acao: None,
            em_acao: false,
            primeiro_clique: None,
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
        self.refazer(cx);
    }

    pub fn coluna(&self) -> f32 {
        self.coluna_minima
    }

    fn refazer(&mut self, cx: &mut Context<Self>) {
        self.ancorar();
        self.arranjo = None;
        cx.notify();
    }

    fn ancorar(&mut self) {
        if self.ancora.is_some() || self.rolagem <= 0.0 {
            return;
        }
        let lugar = self
            .primeiro_visivel
            .zip(self.arranjo.as_ref())
            .and_then(|(indice, arranjo)| arranjo.disposicao.lugar_do(indice));
        self.ancora = lugar.map(|lugar| Ancora {
            indice: lugar.indice,
            andado: (self.rolagem - lugar.topo) / f64::from(lugar.altura),
        });
    }

    pub fn vista(&self) -> Vista {
        self.vista
    }

    pub fn trocar_vista(&mut self, vista: Vista, cx: &mut Context<Self>) {
        if vista != self.vista {
            self.vista = vista;
            self.ancorar();
            self.formar(Rc::new(Some), Duration::ZERO, cx);
            self.refazer(cx);
        }
    }

    pub fn mostrar_legendas(&mut self, legenda: Legenda, cx: &mut Context<Self>) {
        if legenda != self.legenda {
            self.legenda = legenda;
            self.refazer(cx);
        }
    }

    pub fn esperar(&mut self, frase: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.espera = Some(frase.into());
        cx.notify();
    }

    pub fn selecao(&self) -> &Selecao {
        self.escolha.selecao()
    }

    pub fn trocar_selecao(&mut self, selecao: Selecao, cx: &mut Context<Self>) {
        self.escolher(cx, |escolha| escolha.trocar(selecao));
    }

    pub fn revelar(&mut self, indice: usize, cx: &mut Context<Self>) {
        let Some(arranjo) = &self.arranjo else {
            return;
        };
        if let Some(lugar) = arranjo.disposicao.lugar_do(indice) {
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
            let escolha = &self.escolha;
            self.pousos
                .retain(|indice, _| escolha.selecao().contem(*indice));
            cx.emit(EventoDoMosaico::MudouSelecao);
        }
        cx.notify();
    }

    fn em_foco(&self) -> Option<usize> {
        self.escolha.em_foco().or(self.primeiro_visivel)
    }

    fn pronta(&self, indice: usize) -> Option<Miniatura> {
        match self.imagens.get(&indice) {
            Some(Imagem::Pronta(imagem)) => Some(imagem.clone()),
            Some(Imagem::Abrindo { .. } | Imagem::Ausente) | None => None,
        }
    }

    pub fn foto(&self, indice: usize) -> Option<Foto> {
        let visto = self.vistos.iter().find(|visto| visto.indice == indice)?;
        let quadro = self.acervo.quadro(indice);
        let foto = Foto::nova(
            self.acervo.nome(indice),
            quadro.cor,
            visto.foto,
            quadro.altura / quadro.largura,
        );
        Some(match self.pronta(indice) {
            Some(imagem) => foto.com_miniatura(imagem),
            None => foto,
        })
    }

    pub fn contagem(&self) -> Contagem {
        self.contagem
    }

    pub fn rolagem(&self) -> f64 {
        self.rolagem
    }

    pub fn rolagem_maxima(&self) -> f64 {
        let altura = self
            .arranjo
            .as_ref()
            .map_or(0.0, |arranjo| arranjo.disposicao.altura());
        (altura + 2.0 * MARGEM - self.altura_da_janela).max(0.0)
    }

    pub fn rolar_ate(&mut self, posicao: f64, cx: &mut Context<Self>) {
        let nova = posicao.clamp(0.0, self.rolagem_maxima());
        if nova != self.rolagem {
            self.preparo.rolou(self.rolagem, nova, agora(cx));
            self.rolagem = nova;
            if self.arranjo.is_some() {
                self.ancora = None;
            }
            self.chegadas.rolou(agora(cx));
            self.soltar_quando_parar(cx);
            cx.notify();
        }
    }

    fn soltar_quando_parar(&mut self, cx: &mut Context<Self>) {
        self.repouso = cx.spawn(async move |mosaico, cx| {
            cx.background_executor().timer(preload::REPOUSO).await;
            let _janela_fechou = mosaico.update(cx, |_, cx| cx.notify());
        });
    }

    fn arrumar(
        &mut self,
        area: Bounds<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tela {
        self.medir(area.size);
        self.canto = area.origin;
        self.area = area;
        self.seguir_laco(janela, cx);
        self.encerrar_movimentos(cx);
        let Some(arranjo) = &self.arranjo else {
            return Tela {
                pinturas: Vec::new(),
                laco: None,
            };
        };
        let inicio = self.rolagem - MARGEM;
        let fim = inicio + self.altura_da_janela;
        let faixa = self.preparo.faixa(inicio..fim, agora(cx));
        let mut visiveis: Vec<Lugar> = arranjo.disposicao.na_faixa(inicio..fim).collect();
        visiveis.sort_unstable_by_key(|lugar| lugar.indice);
        let proximos: Vec<usize> = arranjo
            .disposicao
            .na_faixa(faixa)
            .map(|lugar| lugar.indice)
            .collect();
        self.aproveitar_sobras(&proximos);
        self.soltar_sobras(janela);
        self.soltar_distantes(&proximos, janela);
        self.fila = visiveis
            .iter()
            .map(|lugar| lugar.indice)
            .chain(proximos)
            .collect();
        self.abrir_da_fila(cx);
        self.primeiro_visivel = visiveis.first().map(|lugar| lugar.indice);
        self.destacar(&visiveis, janela, cx);
        let em_foco = self.em_foco().filter(|_| foco_visivel(&self.foco, janela));
        let pinturas = self.pintar_visiveis(&visiveis, em_foco, janela, cx);
        self.contagem = Contagem {
            visiveis: pinturas.len(),
            visiveis_prontas: pinturas.iter().filter(|p| p.imagem.is_some()).count(),
            na_memoria: self.imagens.len(),
        };
        self.anotar_vistos(&pinturas);
        Tela {
            pinturas,
            laco: self
                .laco
                .as_ref()
                .map(|laco| laco.moldura(self.canto, self.rolagem)),
        }
    }

    fn medir(&mut self, area: Size<Pixels>) {
        self.altura_da_janela = f64::from(f32::from(area.height));
        let pronto = self
            .arranjo
            .as_ref()
            .is_some_and(|arranjo| arranjo.largura == area.width);
        if !pronto {
            self.arranjar(area.width);
        }
        self.rolagem = self.rolagem.min(self.rolagem_maxima());
    }

    fn arranjar(&mut self, largura: Pixels) {
        let arranjo = Arranjo::novo(
            self.acervo.as_ref(),
            largura,
            self.coluna_minima,
            self.vista,
            self.legenda,
        );
        if let Some((ancora, lugar)) = self.ancora.and_then(|ancora| {
            let lugar = arranjo.disposicao.lugar_do(ancora.indice)?;
            Some((ancora, lugar))
        }) {
            self.rolagem = lugar.topo + ancora.andado * f64::from(lugar.altura);
        }
        self.arranjo = Some(arranjo);
    }

    fn anotar_vistos(&mut self, pinturas: &[Pintura]) {
        self.vistos = match &self.despedida {
            Some(despedida) if despedida.esconde_os_novos => despedida
                .fantasmas
                .iter()
                .filter_map(|fantasma| {
                    Some(Visto {
                        indice: fantasma.novo?,
                        foto: fantasma.foto,
                        item: fantasma.item,
                    })
                })
                .collect(),
            _ => pinturas
                .iter()
                .map(|pintura| Visto {
                    indice: pintura.indice,
                    foto: pintura.posto.foto,
                    item: pintura.posto.item,
                })
                .collect(),
        };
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
            .spawn(async move { image::abrir(&acervo.miniatura(indice)?) });
        cx.spawn(async move |mosaico, cx| {
            let imagem = leitura.await.map_or(Imagem::Ausente, Imagem::Pronta);
            let _janela_fechou = mosaico.update(cx, |mosaico, cx| {
                let chegou = matches!(imagem, Imagem::Pronta(_));
                mosaico.imagens.insert(indice, imagem);
                let a_vista = mosaico.vistos.iter().any(|visto| visto.indice == indice);
                if chegou && a_vista && !parado(cx) {
                    mosaico.chegadas.chegar(indice, agora(cx));
                }
                mosaico.abrir_da_fila(cx);
                cx.notify();
            });
        })
    }

    fn pintar_visiveis(
        &mut self,
        visiveis: &[Lugar],
        em_foco: Option<usize>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Pintura> {
        let agora = agora(cx);
        visiveis
            .iter()
            .enumerate()
            .filter_map(|(vez, lugar)| self.pintura(vez, lugar, em_foco, agora, janela, cx))
            .collect()
    }

    fn pintura(
        &mut self,
        vez: usize,
        lugar: &Lugar,
        em_foco: Option<usize>,
        agora: Instant,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Pintura> {
        let indice = lugar.indice;
        let quadro = self.acervo.quadro(indice);
        let arranjo = self.arranjo.as_ref()?;
        let olhar = Olhar {
            area: self.area,
            rolagem: self.rolagem,
        };
        let proporcao = quadro.altura / quadro.largura;
        let novo = arranjo.posto(lugar, proporcao, olhar);
        let posto = match &self.mudanca {
            Some(mudanca) if !mudanca.a_mostra(indice, vez, agora) => return None,
            Some(mudanca) => mudanca.posto(indice, vez, novo, proporcao, agora),
            None => novo,
        };
        let marca = if self.selecao().contem(indice) {
            Marca::Escolhido
        } else if em_foco == Some(indice) {
            Marca::EmFoco
        } else {
            Marca::Nenhuma
        };
        let pouso = self
            .pousos
            .get(&indice)
            .map_or(1.0, |marcha| marcha.andado(curve::EASE_OUT, agora));
        let chegada = self
            .mudanca
            .as_ref()
            .map_or(1.0, |mudanca| mudanca.texto(vez, agora));
        let largura = arranjo.largura_da_linha();
        let dados = self.dados(indice, largura, janela.is_a11y_active());
        let texto = (arranjo.tem_texto() && chegada > 0.0).then(|| {
            let dizeres = self.dizeres(indice, &dados, largura, cx);
            let lugar = arranjo.lugar_do_texto(&Posto { ..posto });
            let mut texto = escrever(dizeres, arranjo.vista, marca, chegada, cx);
            texto.prepaint_as_root(lugar.origin, lugar.size.map(Into::into), janela, cx);
            texto
        });
        let selo = (arranjo.mostra_selo() && chegada > 0.0 && self.em_destaque != Some(indice))
            .then(|| self.acervo.selo(indice))
            .flatten()
            .map(|dizer| {
                let mut selo = so_o_selo(dizer, chegada, cx);
                let foto = posto.foto;
                selo.prepaint_as_root(foto.origin, foto.size.map(Into::into), janela, cx);
                selo
            });
        Some(Pintura {
            indice,
            posto,
            cor: quadro.cor,
            imagem: self.pronta(indice),
            marca,
            abertura: self.chegadas.andado(indice, agora),
            pouso,
            dados,
            texto,
            selo,
        })
    }

    fn dizeres(&self, indice: usize, dados: &[SharedString], largura: Pixels, cx: &App) -> Dizeres {
        let nome = self.acervo.nome(indice).into();
        if self.em_colunas() {
            Dizeres {
                nome,
                ao_lado: self.celulas(dados, largura, cx),
                vao: columns::VAO,
            }
        } else {
            Dizeres {
                nome,
                ao_lado: vec![formato(self.acervo.formato(indice), cx)],
                vao: space::S8,
            }
        }
    }

    fn proxima_batida(&self, agora: Instant) -> Option<Instant> {
        let dos_pousos = self
            .pousos
            .values()
            .filter_map(|marcha| marcha.proxima(agora));
        let da_despedida = self
            .despedida
            .iter()
            .map(|despedida| despedida.marcha.proxima(agora).unwrap_or(agora));
        let da_mudanca = self.mudanca.iter().map(|mudanca| mudanca.desde.max(agora));
        dos_pousos
            .chain(da_despedida)
            .chain(da_mudanca)
            .chain(self.chegadas.proxima(agora))
            .min()
    }
}

impl Render for Mosaico {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moldura = div().relative().size_full().overflow_hidden();
        let falados = Falados::default();
        let a_dizer = Rc::clone(&falados);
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
            .relative()
            .size_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::rodar))
            .on_mouse_move(cx.listener(Self::passar_o_mouse))
            .on_hover(cx.listener(Self::ao_entrar_ou_sair))
            .on_pinch(cx.listener(Self::beliscar))
            .on_key_down(cx.listener(Self::teclar))
            .on_action(cx.listener(Self::escolher_tudo))
            .on_action(cx.listener(Self::ao_fechar))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::apertar))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::pedir_menu))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::soltar))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::soltar));
        if let Some(frase) = self.espera.clone() {
            let espera = GradeEmEspera::nova("espera", self.coluna_minima, frase);
            let espera = match self.vista {
                Vista::Grade => espera.em_quadrados(),
                Vista::Mosaico | Vista::Lista => espera,
            };
            return moldura.child(area.child(espera));
        }
        let mosaico = cx.entity();
        let rolagem = Rolagem {
            posicao: self.rolagem,
            visivel: self.altura_da_janela,
            total: self.altura_da_janela + self.rolagem_maxima(),
        };
        let barra = BarraDeRolagem::nova("rolagem", rolagem)
            .ao_rolar(cx.processor(|mosaico, posicao: f64, _, cx| mosaico.rolar_ate(posicao, cx)));
        let em_colunas = self.em_colunas();
        let encostada = if em_colunas { -space::S12 } else { 0.0 };
        let itens = div()
            .absolute()
            .inset_0()
            .top(px(encostada))
            .child(tela(mosaico.clone(), a_dizer));
        let area = self
            .com_arrasto(area, cx)
            .flex()
            .flex_col()
            .children(em_colunas.then(|| cabecalho(mosaico.clone())))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(itens)
                    .child(barra),
            );
        moldura
            .child(area)
            .children(self.acoes.is_some().then(|| camada_de_acoes(mosaico)))
    }
}

fn tela(mosaico: Entity<Mosaico>, falados: Falados) -> impl IntoElement {
    let (a_pintar, a_dizer) = (mosaico.clone(), Rc::clone(&falados));
    canvas(
        move |area, janela, cx| {
            let tela = mosaico.update(cx, |mosaico, cx| mosaico.arrumar(area, janela, cx));
            let atual = falar(&mosaico, &tela.pinturas, &a_dizer, janela, cx);
            (tela, atual)
        },
        move |_, (tela, atual), janela, cx| {
            pintar(&a_pintar, tela, janela, cx);
            if let Some(mut atual) = atual {
                atual.paint(janela, cx);
            }
            ouvir_cliques(&a_pintar, &falados.borrow(), janela);
            ouvir_laco(&a_pintar, janela, cx);
            pedir_quadros(&a_pintar, janela, cx);
        },
    )
    .size_full()
}

fn pedir_quadros(mosaico: &Entity<Mosaico>, janela: &mut Window, cx: &App) {
    let (deslizando, proxima) = {
        let (mosaico, agora) = (mosaico.read(cx), agora(cx));
        let deslizando = mosaico
            .mudanca
            .as_ref()
            .is_some_and(|mudanca| agora >= mudanca.desde);
        (deslizando, mosaico.proxima_batida(agora))
    };
    na_batida(proxima, janela, cx);
    if deslizando {
        no_proximo_quadro(janela);
    }
}

fn pintar(mosaico: &Entity<Mosaico>, tela: Tela, janela: &mut Window, cx: &mut App) {
    let (agora, cinza) = (agora(cx), cx.tema().background.control);
    let mosaico = mosaico.read(cx);
    let (vista, em_colunas) = (mosaico.vista, mosaico.em_colunas());
    if let Some(despedida) = &mosaico.despedida {
        despedida.pintar(mosaico.rolagem, cinza, agora, janela);
        if despedida.esconde_os_novos {
            return;
        }
    }
    for mut pintura in tela.pinturas {
        if em_colunas && pintura.texto.is_some() {
            riscar_embaixo(pintura.posto.item, janela, cx);
        }
        pintar_item(&pintura, vista, janela, cx);
        for por_cima in [&mut pintura.texto, &mut pintura.selo]
            .into_iter()
            .flatten()
        {
            por_cima.paint(janela, cx);
        }
    }
    if let Some(moldura) = tela.laco {
        pintar_laco(moldura, janela, cx);
    }
}
