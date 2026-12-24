use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Render, RenderImage, Role, SharedString, Size,
    StatefulInteractiveElement, Styled, Window, canvas, div, point, px, size,
};
use rookery_tokens::{Color, curve, duration, radius, space};

use crate::appearance::{ComTema, tinta};
use crate::image::{Miniatura, cobrir};
use crate::keyboard::{Avancar, Fechar, Voltar};
use crate::layer::{Camada, Posicao, suspender};
use crate::motion::clock::{agora, no_proximo_quadro, parado};
use crate::motion::curve::entre;
use crate::motion::painting::pintar_liso;
use crate::motion::playback::Deslize;

const MARGEM: f32 = space::S32;

#[derive(Clone)]
enum Imagem {
    Nenhuma,
    Miniatura(Miniatura),
    Inteira(Arc<RenderImage>),
}

#[derive(Clone)]
pub struct Foto {
    nome: SharedString,
    cor: Color,
    origem: Bounds<Pixels>,
    proporcao: f32,
    imagem: Imagem,
}

impl Foto {
    pub fn nova(
        nome: impl Into<SharedString>,
        cor: Color,
        origem: Bounds<Pixels>,
        altura_por_largura: f32,
    ) -> Self {
        Self {
            nome: nome.into(),
            cor,
            origem,
            proporcao: altura_por_largura
                .max(f32::EPSILON)
                .min(f32::EPSILON.recip()),
            imagem: Imagem::Nenhuma,
        }
    }

    pub fn com_imagem(mut self, imagem: Arc<RenderImage>) -> Self {
        self.imagem = Imagem::Inteira(imagem);
        self
    }

    pub fn origem(&self) -> Bounds<Pixels> {
        self.origem
    }

    pub fn cor(&self) -> Color {
        self.cor
    }

    pub(crate) fn com_miniatura(mut self, imagem: Miniatura) -> Self {
        self.imagem = Imagem::Miniatura(imagem);
        self
    }

    pub(crate) fn nome(&self) -> SharedString {
        self.nome.clone()
    }

    pub(crate) fn proporcao(&self) -> f32 {
        self.proporcao
    }

    pub(crate) fn pintar(&self, lugar: Bounds<Pixels>, raio: f32, janela: &mut Window) {
        let (placa, imagem) = match &self.imagem {
            Imagem::Nenhuma => return pintar_liso(lugar, raio, self.cor, janela),
            Imagem::Miniatura(imagem) => (imagem.placa_cobrindo(lugar), &imagem.placa),
            Imagem::Inteira(imagem) => {
                let medida = imagem.size(0);
                let proporcao = medida.height.0 as f32 / medida.width.0 as f32;
                (cobrir(lugar, proporcao), imagem)
            }
        };
        let _sem_espaco_na_gpu =
            janela.paint_image(lugar, placa, px(raio).into(), imagem.clone(), 0, false);
    }
}

fn aberta_na(tela: Size<Pixels>, proporcao: f32) -> Bounds<Pixels> {
    let cabe = |lado: Pixels| (f32::from(lado) - 2.0 * MARGEM).max(1.0);
    let largura = cabe(tela.width).min(cabe(tela.height) / proporcao);
    let altura = largura * proporcao;
    let origem = point(
        (tela.width - px(largura)) / 2.0,
        (tela.height - px(altura)) / 2.0,
    );
    Bounds::new(origem, size(px(largura), px(altura)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rumo {
    Abrindo,
    Fechando,
}

struct Mergulho {
    foto: Foto,
    rumo: Rumo,
    partida: f32,
    deslize: Option<Deslize>,
}

impl Mergulho {
    fn aberto(&self, agora: Instant) -> f32 {
        let fim = match self.rumo {
            Rumo::Abrindo => 1.0,
            Rumo::Fechando => 0.0,
        };
        self.deslize.map_or(fim, |deslize| {
            entre(self.partida, fim, deslize.andado(curve::SPRING, agora))
        })
    }

    fn lugar(&self, tela: Size<Pixels>, agora: Instant) -> (Bounds<Pixels>, f32) {
        let (de, para) = (self.foto.origem, aberta_na(tela, self.foto.proporcao));
        let aberto = self.aberto(agora);
        let eixo = |de: Pixels, para: Pixels| {
            let (de, para) = (f32::from(de), f32::from(para));
            px(if aberto >= 0.0 {
                entre(de, para, aberto)
            } else {
                entre(para, de, 1.0 - aberto)
            })
        };
        let lugar = Bounds::new(
            point(eixo(de.left(), para.left()), eixo(de.top(), para.top())),
            size(
                eixo(de.size.width, para.size.width).max(px(1.0)),
                eixo(de.size.height, para.size.height).max(px(1.0)),
            ),
        );
        let raio = radius::CONTROL + (radius::PANEL - radius::CONTROL) * aberto.clamp(0.0, 1.0);
        (lugar, raio)
    }

    fn acabou(&self, agora: Instant) -> bool {
        self.deslize.is_none_or(|deslize| deslize.acabou(agora))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FechouPrevia;

pub struct Previa {
    mergulho: Option<Mergulho>,
    foco: FocusHandle,
    antes: Option<FocusHandle>,
}

impl EventEmitter<FechouPrevia> for Previa {}

impl Focusable for Previa {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.foco.clone()
    }
}

impl Previa {
    pub fn nova(cx: &mut Context<Self>) -> Self {
        Self {
            mergulho: None,
            foco: cx.focus_handle(),
            antes: None,
        }
    }

    pub fn aberta(&self) -> bool {
        self.mergulho
            .as_ref()
            .is_some_and(|mergulho| mergulho.rumo == Rumo::Abrindo)
    }

    pub fn abrir(&mut self, foto: Foto, janela: &mut Window, cx: &mut Context<Self>) {
        if !self.aberta() {
            self.antes = janela.focused(cx);
        }
        self.mergulho = Some(Mergulho {
            foto,
            rumo: Rumo::Abrindo,
            partida: 0.0,
            deslize: (!parado(cx)).then(|| Deslize::novo(duration::SLIDE, agora(cx))),
        });
        self.foco.focus(janela, cx);
        cx.notify();
    }

    pub fn trocar_imagem(&mut self, imagem: Arc<RenderImage>, cx: &mut Context<Self>) {
        if let Some(mergulho) = &mut self.mergulho {
            mergulho.foto.imagem = Imagem::Inteira(imagem);
            cx.notify();
        }
    }

    pub fn fechar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if !self.aberta() {
            return;
        }
        let (agora, parado) = (agora(cx), parado(cx));
        self.mergulho = self.mergulho.take().filter(|_| !parado).map(|mergulho| {
            let partida = mergulho.aberto(agora);
            Mergulho {
                rumo: Rumo::Fechando,
                partida,
                deslize: Some(Deslize::novo(duration::SLIDE, agora)),
                ..mergulho
            }
        });
        match self.antes.take() {
            Some(antes) => antes.focus(janela, cx),
            None => janela.blur(cx),
        }
        cx.emit(FechouPrevia);
        cx.notify();
    }

    fn teclar(&mut self, evento: &KeyDownEvent, janela: &mut Window, cx: &mut Context<Self>) {
        if matches!(evento.keystroke.key.as_str(), "space" | "enter") {
            self.fechar(janela, cx);
            cx.stop_propagation();
        }
    }
}

fn desenho(foto: Foto, lugar: Bounds<Pixels>, raio: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), janela, _| foto.pintar(lugar, raio, janela),
    )
    .absolute()
    .size_full()
}

impl Render for Previa {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let raiz = div().absolute();
        let agora = agora(cx);
        let aberta = self.aberta();
        if !aberta
            && self
                .mergulho
                .as_ref()
                .is_some_and(|mergulho| mergulho.acabou(agora))
        {
            self.mergulho = None;
        }
        let Some(mergulho) = &self.mergulho else {
            return raiz;
        };
        if !mergulho.acabou(agora) {
            no_proximo_quadro(janela);
        }
        let (lugar, raio) = mergulho.lugar(janela.viewport_size(), agora);
        let foto = desenho(mergulho.foto.clone(), lugar, raio);
        let tela = Posicao::JanelaInteira;
        if !aberta {
            let voltando = div().size_full().child(foto);
            return raiz.child(suspender(voltando, tela, Camada::Dialogo));
        }
        let cobertura = div()
            .id("previa")
            .role(Role::Dialog)
            .aria_label(mergulho.foto.nome.clone())
            .a11y_synthetic_children(|arvore| arvore.parent_node().set_modal())
            .track_focus(&self.foco)
            .occlude()
            .size_full()
            .bg(tinta(cx.tema().background.veil))
            .on_key_down(cx.listener(Self::teclar))
            .on_action(|_: &Avancar, _, _| {})
            .on_action(|_: &Voltar, _, _| {})
            .on_action(cx.listener(|previa, _: &Fechar, janela, cx| previa.fechar(janela, cx)))
            .on_click(cx.listener(|previa, _, janela, cx| previa.fechar(janela, cx)))
            .child(foto);
        raiz.child(suspender(cobertura, tela, Camada::Dialogo))
    }
}

#[cfg(test)]
mod testes {
    use std::time::Duration;

    use rookery_tokens::neutral;

    use super::*;

    const TELA: Size<Pixels> = Size {
        width: px(864.0),
        height: px(664.0),
    };

    fn mergulho(inicio: Instant) -> Mergulho {
        let origem = Bounds::new(point(px(20.0), px(40.0)), size(px(100.0), px(75.0)));
        Mergulho {
            foto: Foto::nova("gralha", neutral::N300, origem, 0.75),
            rumo: Rumo::Abrindo,
            partida: 0.0,
            deslize: Some(Deslize::novo(duration::SLIDE, inicio)),
        }
    }

    #[test]
    fn a_foto_cresce_do_lugar_dela_passa_do_tamanho_e_volta() {
        let inicio = Instant::now();
        let mergulho = mergulho(inicio);
        let em = |ms| mergulho.lugar(TELA, inicio + Duration::from_millis(ms));
        assert_eq!(em(0), (mergulho.foto.origem, radius::CONTROL));
        let (fim, raio_no_fim) = em(400);
        assert_eq!(fim.size, size(px(800.0), px(600.0)));
        assert_eq!(raio_no_fim, radius::PANEL);
        assert!((0..40).any(|passo| em(passo * 10).0.size.width > px(805.0)));
        assert!((0..40).all(|passo| em(passo * 10).0.size.width <= px(812.0)));
    }

    #[test]
    fn foto_em_pe_cabe_pela_altura() {
        let lugar = aberta_na(TELA, 2.0);
        assert_eq!(lugar.size, size(px(300.0), px(600.0)));
        assert_eq!(lugar.center(), point(px(432.0), px(332.0)));
    }

    #[test]
    fn fechar_no_meio_volta_de_onde_a_foto_esta() {
        let inicio = Instant::now();
        let indo = mergulho(inicio);
        let meio = inicio + Duration::from_millis(100);
        let voltando = Mergulho {
            rumo: Rumo::Fechando,
            partida: indo.aberto(meio),
            deslize: Some(Deslize::novo(duration::SLIDE, meio)),
            foto: indo.foto.clone(),
        };
        assert_eq!(voltando.lugar(TELA, meio), indo.lugar(TELA, meio));
        let fim = voltando.lugar(TELA, meio + duration::SLIDE);
        assert_eq!(fim.0, voltando.foto.origem);
    }
}
