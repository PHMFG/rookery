mod blocks;
mod framing;
mod gestures;
mod scene;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Render,
    RenderImage, Role, StatefulInteractiveElement, Styled, Task, Window, div, size,
};
use image::DynamicImage;
use rookery_tokens::{Color, Theme, radius};

pub use framing::PontoDaImagem;

use crate::control::{contorno_interno, cor_do_anel, foco_visivel};
use crate::preview::Foto;
use crate::slider::Deslizante;

use blocks::{Abrir, Base, Endereco, Grade, Pontos, lado_da_base};
use framing::{Enquadre, Vaga, Zoom, da_fracao, fracao};
use gestures::Mao;
use scene::{Bloco, Cena, tela};

const BLOCOS_POR_VEZ: usize = 8;
const FOLGA: u32 = 1;
const PASSO_DO_DESLIZANTE: f32 = 0.01;
const DESCANSO: Duration = Duration::from_secs(2);

type Tom = fn(&Theme) -> Color;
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
    Aqui(Arc<Pontos>),
    NaoAbriu,
}

pub struct Visor {
    foto: Option<Foto>,
    abrir: Option<Abrir>,
    base: Option<Base>,
    inteira: Inteira,
    leitura: Option<Task<()>>,
    descanso: Option<Task<()>>,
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

impl EventEmitter<EventoDoVisor> for Visor {}

impl Focusable for Visor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Visor {
    pub fn novo(cx: &mut Context<Self>) -> Self {
        cx.on_release(|visor, cx| {
            visor.esquecer(cx);
        })
        .detach();
        Self {
            foto: None,
            abrir: None,
            base: None,
            inteira: Inteira::Fora,
            leitura: None,
            descanso: None,
            blocos: HashMap::new(),
            corte: None,
            a_soltar: Vec::new(),
            zoom: Zoom::Inteira,
            centro: PontoDaImagem::MEIO,
            enquadre: None,
            mao: Mao::Solta,
            prender: None,
            tom: |tema| tema.background.panel,
            foco: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn com_fundo(mut self, tom: fn(&Theme) -> Color) -> Self {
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
        self.esquecer(cx);
        self.foto = Some(foto);
        self.abrir = Some(Arc::new(abrir));
        cx.notify();
    }

    pub fn tirar(&mut self, cx: &mut Context<Self>) {
        self.esquecer(cx);
        cx.notify();
    }

    fn esquecer(&mut self, cx: &mut App) {
        self.soltar_blocos(|_| false);
        if let Some(base) = self.base.take() {
            self.a_soltar.extend(base.imagens());
        }
        for imagem in self.a_soltar.drain(..) {
            cx.drop_image(imagem, None);
        }
        self.foto = None;
        self.abrir = None;
        self.inteira = Inteira::Fora;
        self.descanso = None;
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
            let meio = enquadre.vaga.area.center();
            self.aproximar(zoom, meio, cx);
        }
    }

    pub fn mostrar_inteira(&mut self, cx: &mut Context<Self>) {
        if let Some(enquadre) = &self.enquadre {
            self.trocar_zoom(enquadre.vaga.cabe(), cx);
        }
    }

    pub fn na_tela(&self, ponto: PontoDaImagem) -> Option<Point<Pixels>> {
        Some(self.enquadre?.na_tela(ponto))
    }

    pub fn na_imagem(&self, ponto: Point<Pixels>) -> Option<PontoDaImagem> {
        let enquadre = self.enquadre?;
        let na_area = enquadre.vaga.area.contains(&ponto);
        Some(enquadre.na_imagem(ponto)).filter(|achado| na_area && achado.dentro())
    }

    pub fn deslizante(visor: &Entity<Self>, cx: &App) -> Deslizante {
        let lido = visor.read(cx);
        let faixa = lido
            .base
            .as_ref()
            .and(lido.enquadre)
            .map_or(1.0..=1.0, |enquadre| enquadre.vaga.faixa());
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
            .map(|enquadre| enquadre.vaga.enquadrar(self.zoom, self.centro));
    }

    fn abrir_inteira(&mut self, base_nova: Option<u32>, cx: &mut Context<Self>) {
        let (Some(abrir), None) = (self.abrir.clone(), &self.leitura) else {
            return;
        };
        let de_antes = self.base.as_ref().map(|base| (base.medida, base.lado));
        let na_memoria = match &self.inteira {
            Inteira::Aqui(pontos) => Some(Arc::clone(pontos)),
            Inteira::Fora | Inteira::NaoAbriu => None,
        };
        let pedida = Arc::clone(&abrir);
        let leitura = cx.background_executor().spawn(async move {
            let pontos = match na_memoria {
                Some(pontos) => pontos,
                None => Arc::new(blocks::abrir(&abrir)?),
            };
            let trocada = de_antes.filter(|(medida, _)| *medida != pontos.medida());
            let lado = base_nova.or(trocada.map(|(_, lado)| lado));
            let base = lado.map(|lado| Base::nova(&pontos, lado));
            Some((pontos, base))
        });
        self.leitura = Some(cx.spawn(async move |visor, cx| {
            let aberta = leitura.await;
            let _janela_fechou = visor.update(cx, |visor, cx| {
                visor.leitura = None;
                let atual = visor.abrir.as_ref();
                if atual.is_some_and(|atual| Arc::ptr_eq(atual, &pedida)) {
                    visor.receber(aberta, cx);
                }
                cx.notify();
            });
        }));
    }

    fn receber(&mut self, aberta: Option<(Arc<Pontos>, Option<Base>)>, cx: &mut Context<Self>) {
        self.inteira = match aberta {
            Some((pontos, base)) => {
                if let Some(base) = base {
                    self.trocar_base(base);
                }
                Inteira::Aqui(pontos)
            }
            None => {
                cx.emit(EventoDoVisor::NaoAbriu);
                Inteira::NaoAbriu
            }
        };
    }

    fn trocar_base(&mut self, base: Base) {
        let medida = base.medida;
        let Some(antiga) = self.base.replace(base) else {
            return;
        };
        self.a_soltar.extend(antiga.imagens());
        if antiga.medida != medida {
            self.corte = None;
            self.soltar_blocos(|_| false);
        }
    }

    fn descansar(&mut self, cx: &mut Context<Self>) {
        if self.descanso.is_some() || !matches!(self.inteira, Inteira::Aqui(_)) {
            return;
        }
        self.descanso = Some(cx.spawn(async move |visor, cx| {
            cx.background_executor().timer(DESCANSO).await;
            let _janela_fechou = visor.update(cx, |visor, _| {
                visor.descanso = None;
                visor.inteira = Inteira::Fora;
            });
        }));
    }

    fn arrumar(
        &mut self,
        area: Bounds<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Cena> {
        let foto = self.foto.clone()?;
        let medida = match &self.base {
            Some(base) => size(base.medida.0 as f32, base.medida.1 as f32),
            None => size(1.0, foto.proporcao()),
        };
        let vaga = Vaga {
            area,
            escala: janela.scale_factor(),
            medida,
        };
        let enquadre = vaga.enquadrar(self.zoom, self.centro);
        if self.enquadre.map(|antes| antes.vaga) != Some(vaga) {
            let visor = cx.entity();
            cx.defer(move |cx| visor.update(cx, |_, cx| cx.notify()));
        }
        self.centro = enquadre.centro;
        self.enquadre = Some(enquadre);
        let (blocos, base_em) = self.cobrir(&enquadre, cx);
        for imagem in self.a_soltar.drain(..) {
            let _ja_saiu = janela.drop_image(imagem);
        }
        let base = self.base.as_ref();
        Some(Cena {
            foto,
            base: base.and_then(|base| base.degrau(enquadre.zoom)).cloned(),
            base_em,
            lugar: enquadre.lugar(),
            cabe: enquadre.passa_da_area() == (false, false),
            blocos,
            presos: Vec::new(),
        })
    }

    fn cobrir(
        &mut self,
        enquadre: &Enquadre,
        cx: &mut Context<Self>,
    ) -> (Vec<Bloco>, Vec<Bounds<Pixels>>) {
        let lado = lado_da_base(enquadre.maior_lado_a_vista());
        let inteiro = vec![enquadre.lugar()];
        let Some(base) = &self.base else {
            if matches!(self.inteira, Inteira::Fora) {
                self.abrir_inteira(Some(lado), cx);
            }
            return (Vec::new(), inteiro);
        };
        if self.zoom == Zoom::Inteira && !base.basta_para(enquadre.zoom) && base.pode_crescer(lado)
        {
            if !matches!(self.inteira, Inteira::NaoAbriu) {
                self.abrir_inteira(Some(lado), cx);
            }
            return (Vec::new(), inteiro);
        }
        if base.basta_para(enquadre.zoom) {
            self.soltar_blocos(|_| false);
            self.descansar(cx);
            return (Vec::new(), inteiro);
        }
        self.descanso = None;
        let (area, opaca) = (enquadre.vaga.area, base.opaca);
        let grade = Grade {
            medida: base.medida,
            lugar: enquadre.lugar(),
        };
        let nivel = Grade::nivel(enquadre.zoom);
        let pedidos = grade.a_vista(nivel, area, 0);
        self.cortar(&pedidos, &grade, area, cx);
        let faltam: Vec<_> = pedidos
            .iter()
            .filter(|pedido| !self.blocos.contains_key(pedido))
            .map(|pedido| grade.miolo(*pedido))
            .collect();
        let perto = grade.a_vista(nivel, area, FOLGA);
        self.soltar_blocos(|endereco| {
            if endereco.nivel == nivel {
                perto.contains(endereco)
            } else {
                opaca && !faltam.is_empty() && grade.miolo(*endereco).intersects(&area)
            }
        });
        let mut a_pintar: Vec<_> = self
            .blocos
            .iter()
            .filter(|(endereco, _)| grade.miolo(**endereco).intersects(&area))
            .collect();
        a_pintar.sort_by_key(|(endereco, _)| (endereco.nivel == nivel, !endereco.nivel));
        let blocos = a_pintar
            .into_iter()
            .map(|(endereco, imagem)| Bloco {
                miolo: grade.miolo(*endereco),
                placa: grade.placa(*endereco, imagem),
                imagem: Arc::clone(imagem),
            })
            .collect();
        (blocos, if opaca { inteiro } else { faltam })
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
            Inteira::Fora => return self.abrir_inteira(None, cx),
            Inteira::NaoAbriu => return,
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
                    .then(|| contorno_interno(radius::CONTROL, cor_do_anel(janela, cx))),
            )
    }
}

#[cfg(test)]
mod testes {
    use gpui::{TestAppContext, VisualTestContext, point, px};
    use rookery_tokens::{Brand, ColorMode, neutral};

    use super::*;

    const LARGURA: u32 = 9000;
    const ALTURA: u32 = 7000;

    fn aberto(cx: &mut TestAppContext) -> (Entity<Visor>, &mut VisualTestContext) {
        cx.update(|cx| crate::iniciar(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("as fontes vêm no pacote");
        let (visor, cx) = cx.add_window_view(|_, cx| {
            let mut visor = Visor::novo(cx);
            let foto = Foto::nova("prova", neutral::N300, Bounds::default(), 0.75);
            let abrir = || Some(DynamicImage::new_rgb8(LARGURA, ALTURA));
            visor.mostrar(foto, abrir, cx);
            visor
        });
        cx.simulate_resize(size(px(900.0), px(600.0)));
        cx.run_until_parked();
        descansar(cx);
        (visor, cx)
    }

    fn descansar(cx: &VisualTestContext) {
        cx.executor().advance_clock(DESCANSO);
        cx.run_until_parked();
    }

    fn so_a_base(visor: &Entity<Visor>, cx: &mut VisualTestContext) -> bool {
        visor.read_with(cx, |visor, _| {
            visor.base.is_some()
                && visor.blocos.is_empty()
                && matches!(visor.inteira, Inteira::Fora)
        })
    }

    #[gpui::test]
    fn com_a_imagem_inteira_na_tela_so_a_copia_reduzida_fica_na_memoria(cx: &mut TestAppContext) {
        let (visor, cx) = aberto(cx);
        assert!(so_a_base(&visor, cx));
        visor.update(cx, |visor, cx| visor.trocar_zoom(1.0, cx));
        cx.run_until_parked();
        assert!(!so_a_base(&visor, cx));
        visor.update(cx, Visor::mostrar_inteira);
        cx.run_until_parked();
        let sairam = visor.read_with(cx, |visor, _| {
            visor.blocos.is_empty() && visor.a_soltar.is_empty()
        });
        assert!(sairam, "os blocos saem no mesmo quadro");
        descansar(cx);
        assert!(so_a_base(&visor, cx));
    }

    #[gpui::test]
    fn a_janela_que_cresce_ganha_uma_copia_maior_e_nao_blocos(cx: &mut TestAppContext) {
        let (visor, cx) = aberto(cx);
        cx.simulate_resize(size(px(1500.0), px(1000.0)));
        cx.run_until_parked();
        descansar(cx);
        assert!(so_a_base(&visor, cx));
        let basta = visor.read_with(cx, |visor, _| {
            let base = visor.base.as_ref()?;
            Some(base.basta_para(visor.zoom()?))
        });
        assert_eq!(basta, Some(true));
    }

    #[gpui::test]
    fn arrastar_pela_imagem_nao_junta_blocos_na_memoria(cx: &mut TestAppContext) {
        let (visor, cx) = aberto(cx);
        visor.update(cx, |visor, cx| visor.trocar_zoom(1.0, cx));
        let mut mais = 0;
        for passo in 0..40 {
            let lado = if passo < 20 { -150.0 } else { 150.0 };
            visor.update(cx, |visor, cx| visor.mover(point(px(lado), px(-90.0)), cx));
            cx.run_until_parked();
            mais = mais.max(visor.read_with(cx, |visor, _| visor.blocos.len()));
        }
        assert!((20..=60).contains(&mais), "{mais} blocos");
    }

    #[gpui::test]
    fn com_transparencia_a_copia_reduzida_so_aparece_onde_falta_bloco(cx: &mut TestAppContext) {
        let cena = |visor: &Entity<Visor>, cx: &mut VisualTestContext| {
            cx.update(|janela, cx| {
                visor.update(cx, |visor, cx| {
                    let area = visor.enquadre?.vaga.area;
                    visor.arrumar(area, janela, cx)
                })
            })
            .expect("a imagem já apareceu")
        };
        let (visor, cx) = aberto(cx);
        for transparente in [false, true] {
            visor.update(cx, |visor, cx| {
                let foto = Foto::nova("prova", neutral::N300, Bounds::default(), 0.75);
                let abrir = move || {
                    Some(if transparente {
                        DynamicImage::new_rgba8(LARGURA, ALTURA)
                    } else {
                        DynamicImage::new_rgb8(LARGURA, ALTURA)
                    })
                };
                visor.mostrar(foto, abrir, cx);
            });
            cx.run_until_parked();
            visor.update(cx, |visor, cx| visor.trocar_zoom(1.0, cx));
            let antes = cena(&visor, cx);
            assert!(antes.blocos.is_empty() && !antes.base_em.is_empty());
            cx.run_until_parked();
            let depois = cena(&visor, cx);
            assert!(!depois.blocos.is_empty());
            assert_eq!(depois.base_em.is_empty(), transparente);
        }
    }
}
