use std::time::Instant;

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Entity, Hitbox, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, RenderOnce, Styled, Window, canvas,
    px,
};
use rookery_tokens::{Color, curve, duration, front};

use crate::motion::bands::Celula;
use crate::motion::clock::{agora, na_batida, parado};
use crate::motion::front::{Avanco, Lado, Origem, no_anel};
use crate::motion::painting::{em_celulas, grade_de, pintar_celulas, pintar_liso};
use crate::motion::playback::Marcha;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tinta {
    Repouso,
    Hover,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Passagem {
    marcha: Marcha,
    lado: Lado,
    para: Tinta,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bicada {
    marcha: Marcha,
    ponto: Point<Pixels>,
}

#[derive(Default)]
pub(crate) struct Resposta {
    dentro: bool,
    passagem: Option<Passagem>,
    bicada: Option<Bicada>,
}

impl Resposta {
    fn passar(&mut self, dentro: bool, lado: Lado, agora: Instant, parado: bool) {
        if dentro != self.dentro {
            self.dentro = dentro;
            self.passagem = match self.passagem {
                _ if parado => None,
                Some(mut passagem) if !passagem.marcha.acabou(agora) => {
                    passagem.marcha.inverter(agora);
                    Some(passagem)
                }
                Some(_) | None => Some(Passagem {
                    marcha: Marcha::nova(duration::RESPONSE, agora),
                    lado,
                    para: if dentro { Tinta::Hover } else { Tinta::Repouso },
                }),
            };
        }
        self.passagem = self
            .passagem
            .filter(|passagem| !passagem.marcha.acabou(agora));
        self.bicada = self.bicada.filter(|bicada| !bicada.marcha.acabou(agora));
    }

    fn proxima(&self, agora: Instant) -> Option<Instant> {
        let da_passagem = self
            .passagem
            .and_then(|passagem| passagem.marcha.proxima(agora));
        let da_bicada = self.bicada.and_then(|bicada| bicada.marcha.proxima(agora));
        [da_passagem, da_bicada].into_iter().flatten().min()
    }

    fn em_hover(&self, grade: (usize, usize), agora: Instant) -> impl Fn(Celula) -> bool + use<> {
        let dentro = self.dentro;
        let passagem = self.passagem.map(|passagem| {
            let andado = passagem.marcha.andado(curve::EASE_OUT, agora);
            let passou = Avanco::do_lado(passagem.lado, front::MEDIUM, andado).na(grade);
            (passou, passagem.para == Tinta::Hover)
        });
        move |celula| passagem.map_or(dentro, |(passou, para_hover)| passou(celula) == para_hover)
    }
}

fn lado_mais_perto(area: Bounds<Pixels>, ponto: Point<Pixels>) -> Lado {
    let distancias = [
        (ponto.x - area.left(), Lado::Esquerda),
        (area.right() - ponto.x, Lado::Direita),
        (ponto.y - area.top(), Lado::Cima),
        (area.bottom() - ponto.y, Lado::Baixo),
    ];
    distancias
        .into_iter()
        .min_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)))
        .map_or(Lado::Esquerda, |(_, lado)| lado)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tons {
    pub repouso: Option<Color>,
    pub hover: Option<Color>,
    pub bicada: Option<Color>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Aceso {
    ComOMouse,
    PorFora(bool),
}

#[derive(IntoElement)]
pub(crate) struct Fundo {
    id: ElementId,
    raio: f32,
    tons: Tons,
    aceso: Aceso,
}

impl Fundo {
    pub fn novo(id: ElementId, raio: f32, tons: Tons) -> Self {
        Self {
            id,
            raio,
            tons,
            aceso: Aceso::ComOMouse,
        }
    }

    pub fn aceso(mut self, aceso: bool) -> Self {
        self.aceso = Aceso::PorFora(aceso);
        self
    }
}

impl Tons {
    fn pintar(
        self,
        area: Bounds<Pixels>,
        raio: f32,
        resposta: &Resposta,
        agora: Instant,
        janela: &mut Window,
    ) {
        if let Some(cor) = self.repouso {
            pintar_liso(area, raio, cor, janela);
        }
        let grade = grade_de(area);
        if let Some(cor) = self.hover {
            let em_hover = resposta.em_hover(grade, agora);
            pintar_celulas(area, raio, cor, em_hover, janela);
        }
        if let (Some(cor), Some(bicada)) = (self.bicada, resposta.bicada) {
            let (coluna, linha) = em_celulas(area, area.origin + bicada.ponto);
            let origem = Origem::Ponto { coluna, linha };
            let andado = bicada.marcha.andado(curve::EASE_OUT, agora);
            let alcance = andado * (origem.maior(grade) + front::SMALL);
            let acesa = |celula| {
                let distancia = origem.distancia(celula, grade);
                no_anel(distancia, celula, alcance, front::SMALL)
            };
            pintar_celulas(area, raio, cor, acesa, janela);
        }
    }
}

impl RenderOnce for Fundo {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let resposta = janela.use_keyed_state(self.id, cx, |_, _| Resposta::default());
        let (raio, tons, aceso) = (self.raio, self.tons, self.aceso);
        canvas(
            |area, janela, _| janela.insert_hitbox(area, HitboxBehavior::Normal),
            move |area, alvo, janela, cx| {
                let agora = agora(cx);
                let parado = parado(cx) || janela.last_input_was_keyboard();
                let dentro = tons.hover.is_some()
                    && match aceso {
                        Aceso::ComOMouse => em_cima(&alvo, janela, cx),
                        Aceso::PorFora(aceso) => aceso,
                    };
                let lado = lado_mais_perto(area, janela.mouse_position());
                let proxima = resposta.update(cx, |resposta, _| {
                    resposta.passar(dentro, lado, agora, parado);
                    tons.pintar(area, raio, resposta, agora, janela);
                    resposta.proxima(agora)
                });
                na_batida(proxima, janela, cx);
                if tons.hover.is_some() && aceso == Aceso::ComOMouse {
                    seguir_mouse(alvo.clone(), dentro, janela);
                }
                if tons.bicada.is_some() {
                    ouvir_toque(alvo, resposta, janela);
                }
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

fn em_cima(alvo: &Hitbox, janela: &Window, cx: &App) -> bool {
    alvo.is_hovered(janela) && !cx.has_active_drag()
}

fn seguir_mouse(alvo: Hitbox, dentro: bool, janela: &mut Window) {
    let vista = janela.current_view();
    janela.on_mouse_event(move |_: &MouseMoveEvent, fase, janela, cx| {
        if fase == DispatchPhase::Capture && em_cima(&alvo, janela, cx) != dentro {
            cx.notify(vista);
        }
    });
}

fn ouvir_toque(alvo: Hitbox, resposta: Entity<Resposta>, janela: &mut Window) {
    janela.on_mouse_event(move |evento: &MouseDownEvent, fase, janela, cx| {
        let tocou = fase.bubble() && evento.button == MouseButton::Left;
        if tocou && alvo.is_hovered(janela) && !parado(cx) {
            let marcha = Marcha::nova(duration::NOTICE, agora(cx));
            resposta.update(cx, |resposta, cx| {
                resposta.bicada = Some(Bicada {
                    marcha,
                    ponto: evento.position - alvo.bounds.origin,
                });
                cx.notify();
            });
        }
    });
}

#[cfg(test)]
mod testes {
    use gpui::{point, size};

    use super::*;

    const GRADE: (usize, usize) = (25, 7);

    fn em_hover(resposta: &Resposta, agora: Instant) -> usize {
        let acesa = resposta.em_hover(GRADE, agora);
        (0..GRADE.1)
            .flat_map(|linha| (0..GRADE.0).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| acesa(*celula))
            .count()
    }

    #[test]
    fn a_frente_entra_pelo_lado_do_mouse() {
        let area = Bounds::new(point(px(10.0), px(10.0)), size(px(100.0), px(28.0)));
        let em = |x: f32, y: f32| lado_mais_perto(area, point(px(x), px(y)));
        assert_eq!(em(12.0, 24.0), Lado::Esquerda);
        assert_eq!(em(108.0, 24.0), Lado::Direita);
        assert_eq!(em(60.0, 11.0), Lado::Cima);
        assert_eq!(em(60.0, 45.0), Lado::Baixo);
    }

    #[test]
    fn sair_no_meio_volta_pelo_mesmo_caminho() {
        let inicio = Instant::now();
        let mut resposta = Resposta::default();
        resposta.passar(true, Lado::Esquerda, inicio, false);
        assert!(em_hover(&resposta, inicio) > 0);
        let meio = inicio + duration::BEAT * 4;
        let antes = em_hover(&resposta, meio);
        resposta.passar(false, Lado::Direita, meio, false);
        assert!(em_hover(&resposta, meio) < antes);
        assert_eq!(resposta.passagem.map(|p| p.lado), Some(Lado::Esquerda));
        let fim = meio + duration::RESPONSE;
        resposta.passar(false, Lado::Direita, fim, false);
        assert_eq!((em_hover(&resposta, fim), resposta.passagem), (0, None));
    }

    #[test]
    fn sair_depois_de_completo_apaga_a_partir_do_lado_da_saida() {
        let inicio = Instant::now();
        let mut resposta = Resposta::default();
        resposta.passar(true, Lado::Esquerda, inicio, false);
        let cheio = inicio + duration::RESPONSE;
        assert_eq!(em_hover(&resposta, cheio), GRADE.0 * GRADE.1);
        resposta.passar(false, Lado::Direita, cheio, false);
        let acesa = resposta.em_hover(GRADE, cheio);
        assert!(acesa(Celula {
            coluna: 0,
            linha: 0
        }));
        assert!(!acesa(Celula {
            coluna: 24,
            linha: 0
        }));
    }

    #[test]
    fn com_movimento_reduzido_a_cor_troca_de_uma_vez() {
        let inicio = Instant::now();
        let mut resposta = Resposta::default();
        resposta.passar(true, Lado::Esquerda, inicio, true);
        assert_eq!(em_hover(&resposta, inicio), GRADE.0 * GRADE.1);
        assert_eq!(resposta.proxima(inicio), None);
    }
}
