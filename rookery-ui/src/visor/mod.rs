mod blocos;
mod enquadre;
mod gestos;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ContentMask, Context, CursorStyle,
    Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, Point, Render, RenderImage, Role, StatefulInteractiveElement, Styled,
    Task, Window, canvas, div, px, quad, size, transparent_black,
};
use image::DynamicImage;
use rookery_tokens::{Cor, Tema, raio};

pub use enquadre::PontoDaImagem;

use crate::aparencia::{ComTema, tinta};
use crate::deslizante::Deslizante;
use crate::peca::{contorno_interno, cor_do_anel, foco_visivel};
use crate::previa::Foto;

use blocos::{Abrir, Base, Endereco, Grade, Pontos};
use enquadre::{Enquadre, Moldura, Zoom, da_fracao, fracao};
use gestos::{Mao, ouvir_arrasto};

const BLOCOS_POR_VEZ: usize = 8;
const FOLGA: u32 = 1;
const PASSO_DO_DESLIZANTE: f32 = 0.01;

type Tom = fn(&Tema) -> Cor;
type Prender = Rc<dyn Fn(&mut App) -> Vec<Preso>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventoDoVisor {
    Clicou(PontoDaImagem),
    NaoAbriu,
}

pub struct Preso {
    ponto: PontoDaImagem,
    peca: AnyElement,
}

impl Preso {
    pub fn novo(ponto: PontoDaImagem, peca: impl IntoElement) -> Self {
        Self {
            ponto,
            peca: peca.into_any_element(),
        }
    }
}

enum Inteira {
    Fora,
    Abrindo { _tarefa: Task<()> },
    Aqui(Arc<Pontos>),
    NaoAbriu,
}

pub struct Visor {
    foto: Option<Foto>,
    abrir: Option<Abrir>,
    base: Option<Base>,
    inteira: Inteira,
    blocos: HashMap<Endereco, Arc<RenderImage>>,
    corte: Option<Task<()>>,
    a_soltar: Vec<Arc<RenderImage>>,
    zoom: Zoom,
    centro: PontoDaImagem,
    enquadre: Option<Enquadre>,
    mao: Mao,
    prender: Option<Prender>,
    tom: Tom,
    foco: FocusHandle,
}

struct Bloco {
    miolo: Bounds<Pixels>,
    placa: Bounds<Pixels>,
    imagem: Arc<RenderImage>,
}

struct Cena {
    foto: Foto,
    base: Option<Arc<RenderImage>>,
    lugar: Bounds<Pixels>,
    blocos: Vec<Bloco>,
    presos: Vec<AnyElement>,
}

impl EventEmitter<EventoDoVisor> for Visor {}

impl Focusable for Visor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Visor {
    pub fn novo(cx: &mut Context<Self>) -> Self {
        cx.on_release(|visor, cx| {
            visor.esquecer();
            for imagem in visor.a_soltar.drain(..) {
                cx.drop_image(imagem, None);
            }
        })
        .detach();
        Self {
            foto: None,
            abrir: None,
            base: None,
            inteira: Inteira::Fora,
            blocos: HashMap::new(),
            corte: None,
            a_soltar: Vec::new(),
            zoom: Zoom::Inteira,
            centro: PontoDaImagem::MEIO,
            enquadre: None,
            mao: Mao::Solta,
            prender: None,
            tom: |tema| tema.fundo.painel,
            foco: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn com_fundo(mut self, tom: fn(&Tema) -> Cor) -> Self {
        self.tom = tom;
        self
    }

    pub fn prender(mut self, presos: impl Fn(&mut App) -> Vec<Preso> + 'static) -> Self {
        self.prender = Some(Rc::new(presos));
        self
    }

    pub fn mostrar(
        &mut self,
        foto: Foto,
        abrir: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        self.esquecer();
        self.foto = Some(foto);
        self.abrir = Some(Arc::new(abrir));
        self.abrir_inteira(cx);
        cx.notify();
    }

    pub fn tirar(&mut self, cx: &mut Context<Self>) {
        self.esquecer();
        cx.notify();
    }

    fn esquecer(&mut self) {
        self.soltar_blocos(|_| false);
        if let Some(base) = self.base.take() {
            self.a_soltar.extend(base.imagens());
        }
        self.foto = None;
        self.abrir = None;
        self.inteira = Inteira::Fora;
        self.corte = None;
        self.zoom = Zoom::Inteira;
        self.centro = PontoDaImagem::MEIO;
        self.enquadre = None;
        self.mao = Mao::Solta;
    }

    pub fn zoom(&self) -> Option<f32> {
        self.base.as_ref()?;
        Some(self.enquadre?.zoom)
    }

    pub fn trocar_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        if let Some(enquadre) = &self.enquadre {
            let meio = enquadre.moldura.area.center();
            self.aproximar(zoom, meio, cx);
        }
    }

    pub fn mostrar_inteira(&mut self, cx: &mut Context<Self>) {
        self.trocar_zoom(0.0, cx);
    }

    pub fn na_tela(&self, ponto: PontoDaImagem) -> Option<Point<Pixels>> {
        Some(self.enquadre?.na_tela(ponto))
    }

    pub fn na_imagem(&self, ponto: Point<Pixels>) -> Option<PontoDaImagem> {
        let enquadre = self.enquadre?;
        let na_area = enquadre.moldura.area.contains(&ponto);
        Some(enquadre.na_imagem(ponto)).filter(|achado| na_area && achado.dentro())
    }

    pub fn deslizante(visor: &Entity<Self>, cx: &App) -> Deslizante {
        let lido = visor.read(cx);
        let faixa = lido
            .base
            .as_ref()
            .and(lido.enquadre)
            .map_or(1.0..=1.0, |enquadre| enquadre.moldura.faixa());
        let andado = lido.zoom().map_or(0.0, |zoom| fracao(zoom, &faixa));
        let (dita, visor) = (faixa.clone(), visor.clone());
        Deslizante::novo("zoom", "Zoom", andado, 0.0..=1.0)
            .passo(PASSO_DO_DESLIZANTE)
            .dizer(move |andado| por_cento(da_fracao(andado, &dita)))
            .ao_mudar(move |andado, _, cx| {
                let zoom = da_fracao(andado, &faixa);
                visor.update(cx, |visor, cx| visor.trocar_zoom(zoom, cx));
            })
    }

    fn aproximar(&mut self, zoom: f32, fixo: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(_), Some(enquadre)) = (&self.base, &self.enquadre) else {
            return;
        };
        let novo = enquadre.aproximar(zoom, fixo);
        if novo != (self.zoom, self.centro) {
            (self.zoom, self.centro) = novo;
            self.reenquadrar();
            cx.notify();
        }
    }

    fn mover(&mut self, passo: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(enquadre) = &self.enquadre {
            let centro = enquadre.mover(passo);
            if centro != self.centro {
                self.centro = centro;
                self.reenquadrar();
                cx.notify();
            }
        }
    }

    fn reenquadrar(&mut self) {
        self.enquadre = self
            .enquadre
            .map(|enquadre| enquadre.moldura.enquadrar(self.zoom, self.centro));
    }

    fn abrir_inteira(&mut self, cx: &mut Context<Self>) {
        let Some(abrir) = self.abrir.clone() else {
            return;
        };
        let sem_base = self.base.is_none();
        let leitura = cx.background_executor().spawn(async move {
            let pontos = blocos::abrir(&abrir)?;
            let base = sem_base.then(|| Base::nova(&pontos));
            Some((pontos, base))
        });
        let tarefa = cx.spawn(async move |visor, cx| {
            let aberta = leitura.await;
            let _janela_fechou = visor.update(cx, |visor, cx| visor.receber(aberta, cx));
        });
        self.inteira = Inteira::Abrindo { _tarefa: tarefa };
    }

    fn receber(&mut self, aberta: Option<(Pontos, Option<Base>)>, cx: &mut Context<Self>) {
        self.inteira = match aberta {
            Some((pontos, base)) => {
                self.base = self.base.take().or(base);
                Inteira::Aqui(Arc::new(pontos))
            }
            None => {
                cx.emit(EventoDoVisor::NaoAbriu);
                Inteira::NaoAbriu
            }
        };
        cx.notify();
    }

    fn arrumar(
        &mut self,
        area: Bounds<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Cena> {
        for imagem in self.a_soltar.drain(..) {
            let _ja_saiu = janela.drop_image(imagem);
        }
        let foto = self.foto.clone()?;
        let medida = match &self.base {
            Some(base) => size(base.medida.0 as f32, base.medida.1 as f32),
            None => size(1.0, foto.proporcao()),
        };
        let moldura = Moldura {
            area,
            escala: janela.scale_factor(),
            medida,
        };
        let enquadre = moldura.enquadrar(self.zoom, self.centro);
        if self.enquadre.map(|antes| antes.moldura) != Some(moldura) {
            let visor = cx.entity();
            cx.defer(move |cx| visor.update(cx, |_, cx| cx.notify()));
        }
        self.centro = enquadre.centro;
        self.enquadre = Some(enquadre);
        let blocos = self.blocos_da_cena(&enquadre, cx);
        let base = self.base.as_ref();
        Some(Cena {
            foto,
            base: base.and_then(|base| base.degrau(enquadre.zoom)).cloned(),
            lugar: enquadre.lugar(),
            blocos,
            presos: Vec::new(),
        })
    }

    fn blocos_da_cena(&mut self, enquadre: &Enquadre, cx: &mut Context<Self>) -> Vec<Bloco> {
        let Some(base) = &self.base else {
            return Vec::new();
        };
        if base.basta_para(enquadre.zoom) {
            self.soltar_blocos(|_| false);
            if matches!(self.inteira, Inteira::Aqui(_) | Inteira::Abrindo { .. }) {
                self.inteira = Inteira::Fora;
            }
            return Vec::new();
        }
        let area = enquadre.moldura.area;
        let grade = Grade {
            medida: base.medida,
            lugar: enquadre.lugar(),
        };
        let nivel = Grade::nivel(enquadre.zoom);
        let pedidos = grade.a_vista(nivel, area, 0);
        self.cortar(&pedidos, &grade, area, cx);
        let completo = pedidos
            .iter()
            .all(|pedido| self.blocos.contains_key(pedido));
        let perto = grade.a_vista(nivel, area, FOLGA);
        self.soltar_blocos(|endereco| {
            if endereco.nivel == nivel {
                perto.contains(endereco)
            } else {
                !completo && grade.miolo(*endereco).intersects(&area)
            }
        });
        let mut a_pintar: Vec<_> = self
            .blocos
            .iter()
            .filter(|(endereco, _)| grade.miolo(**endereco).intersects(&area))
            .collect();
        a_pintar.sort_by_key(|(endereco, _)| (endereco.nivel == nivel, !endereco.nivel));
        a_pintar
            .into_iter()
            .map(|(endereco, imagem)| Bloco {
                miolo: grade.miolo(*endereco),
                placa: grade.placa(*endereco, imagem),
                imagem: Arc::clone(imagem),
            })
            .collect()
    }

    fn cortar(
        &mut self,
        pedidos: &[Endereco],
        grade: &Grade,
        area: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let mut faltam: Vec<Endereco> = pedidos
            .iter()
            .filter(|pedido| !self.blocos.contains_key(pedido))
            .copied()
            .collect();
        if faltam.is_empty() || self.corte.is_some() {
            return;
        }
        let pontos = match &self.inteira {
            Inteira::Aqui(pontos) => Arc::clone(pontos),
            Inteira::Fora => return self.abrir_inteira(cx),
            Inteira::Abrindo { .. } | Inteira::NaoAbriu => return,
        };
        let do_meio = |endereco: &Endereco| {
            let desvio = grade.miolo(*endereco).center() - area.center();
            f32::from(desvio.x).hypot(f32::from(desvio.y))
        };
        faltam.sort_by(|um, outro| do_meio(um).total_cmp(&do_meio(outro)));
        faltam.truncate(BLOCOS_POR_VEZ);
        let corte = cx.background_executor().spawn(async move {
            faltam
                .into_iter()
                .map(|endereco| (endereco, pontos.cortar(endereco)))
                .collect::<Vec<_>>()
        });
        self.corte = Some(cx.spawn(async move |visor, cx| {
            let cortados = corte.await;
            let _janela_fechou = visor.update(cx, |visor, cx| {
                visor.corte = None;
                visor.blocos.extend(cortados);
                cx.notify();
            });
        }));
    }

    fn soltar_blocos(&mut self, fica: impl Fn(&Endereco) -> bool) {
        let saem = self.blocos.extract_if(|endereco, _| !fica(endereco));
        self.a_soltar.extend(saem.map(|(_, imagem)| imagem));
    }
}

fn por_cento(zoom: f32) -> String {
    format!("{:.0}%", zoom * 100.0)
}

fn por_presos(
    visor: &Entity<Visor>,
    area: Bounds<Pixels>,
    janela: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let Some((prender, enquadre)) = visor.read_with(cx, |visor, _| {
        Some((visor.prender.clone()?, visor.enquadre?))
    }) else {
        return Vec::new();
    };
    prender(cx)
        .into_iter()
        .map(|preso| (enquadre.na_tela(preso.ponto), preso.peca))
        .filter(|(ponto, _)| area.contains(ponto))
        .map(|(ponto, peca)| {
            let mut peca = div()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(peca)
                .into_any_element();
            let medida = peca.layout_as_root(AvailableSpace::min_size(), janela, cx);
            let canto = Bounds::centered_at(ponto, medida).origin;
            peca.prepaint_at(canto, janela, cx);
            peca
        })
        .collect()
}

fn pintar(cena: Cena, area: Bounds<Pixels>, fundo: Cor, janela: &mut Window, cx: &mut App) {
    let mascara = Some(ContentMask { bounds: area });
    janela.with_content_mask(mascara, |janela| {
        let cabe = area.contains(&cena.lugar.origin) && area.contains(&cena.lugar.bottom_right());
        let raio_da_foto = if cabe { raio::CONTROLE } else { 0.0 };
        match cena.base {
            Some(base) => {
                let _sem_espaco_na_gpu = janela.paint_image(
                    cena.lugar,
                    cena.lugar,
                    px(raio_da_foto).into(),
                    base,
                    0,
                    false,
                );
            }
            None => cena.foto.pintar(cena.lugar, raio_da_foto, janela),
        }
        for bloco in cena.blocos {
            let _sem_espaco_na_gpu = janela.paint_image(
                bloco.miolo,
                bloco.placa,
                px(0.0).into(),
                bloco.imagem,
                0,
                false,
            );
        }
        arredondar(area, fundo, janela);
        for mut preso in cena.presos {
            preso.paint(janela, cx);
        }
    });
}

fn arredondar(area: Bounds<Pixels>, fundo: Cor, janela: &mut Window) {
    let canto = px(raio::CONTROLE);
    janela.paint_quad(quad(
        area.dilate(canto),
        canto * 2.0,
        transparent_black(),
        canto,
        tinta(fundo),
        BorderStyle::Solid,
    ));
}

fn tela(visor: Entity<Visor>) -> impl IntoElement {
    let a_pintar = visor.clone();
    canvas(
        move |area, janela, cx| {
            let mut cena = visor.update(cx, |visor, cx| visor.arrumar(area, janela, cx))?;
            let mascara = Some(ContentMask { bounds: area });
            cena.presos =
                janela.with_content_mask(mascara, |janela| por_presos(&visor, area, janela, cx));
            Some(cena)
        },
        move |area, cena, janela, cx| {
            if let Some(cena) = cena {
                let fundo = (a_pintar.read(cx).tom)(&cx.tema());
                pintar(cena, area, fundo, janela, cx);
            }
            ouvir_arrasto(&a_pintar, janela, cx);
        },
    )
    .size_full()
}

impl Render for Visor {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let nome = self.foto.as_ref().map(Foto::nome).unwrap_or_default();
        let anda = self
            .enquadre
            .is_some_and(|enquadre| enquadre.passa_da_area() != (false, false));
        let mao = match (self.mao, anda) {
            (Mao::Arrastando(_), _) => CursorStyle::ClosedHand,
            (_, true) => CursorStyle::OpenHand,
            (_, false) => CursorStyle::Arrow,
        };
        let descricao = self
            .zoom()
            .map(|zoom| format!("Zoom de {}", por_cento(zoom)));
        div()
            .id("visor")
            .role(Role::Image)
            .aria_label(nome)
            .aria_description(descricao.unwrap_or_default())
            .track_focus(&self.foco)
            .relative()
            .size_full()
            .cursor(mao)
            .on_scroll(cx.listener(Self::rolar))
            .on_pinch(cx.listener(Self::beliscar))
            .on_key_down(cx.listener(Self::teclar))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::apertar))
            .child(tela(cx.entity()))
            .children(
                foco_visivel(&self.foco, janela)
                    .then(|| contorno_interno(raio::CONTROLE, cor_do_anel(janela, cx))),
            )
    }
}
