use gpui::{
    App, Context, Entity, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PinchEvent, Pixels, Point, ScrollEvent, Window, point, px,
};
use rookery_tokens::espaco;

use super::enquadre::{TAMANHO_REAL, Zoom, degrau};
use super::{EventoDoVisor, Visor};

const LINHA_DA_RODA: f32 = 40.0;
const RODA_POR_DOBRO: f32 = 120.0;
const PASSO_DO_ZOOM: f32 = 1.25;
const PASSO_DA_SETA: f32 = 2.0 * espaco::E32;
const PASSOS_LARGOS: f32 = 4.0;
const TREMOR: f32 = espaco::E4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mao {
    Solta,
    Apertada(Point<Pixels>),
    Arrastando(Point<Pixels>),
}

impl Visor {
    pub(super) fn rolar(
        &mut self,
        evento: &ScrollEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let passo = evento.delta.pixel_delta(px(LINHA_DA_RODA));
        if evento.modifiers.platform {
            let vezes = (f32::from(passo.y) / RODA_POR_DOBRO).exp2();
            self.multiplicar(vezes, evento.position, cx);
        } else {
            self.mover(passo, cx);
        }
    }

    pub(super) fn beliscar(
        &mut self,
        evento: &PinchEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.multiplicar(1.0 + evento.delta, evento.position, cx);
    }

    fn multiplicar(&mut self, vezes: f32, fixo: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(zoom) = self.zoom() {
            self.aproximar(zoom * vezes, fixo, cx);
        }
    }

    pub(super) fn teclar(
        &mut self,
        evento: &KeyDownEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let teclas = &evento.keystroke;
        if teclas.modifiers.control || teclas.modifiers.alt {
            return;
        }
        let Some(zoom) = self.zoom() else {
            return;
        };
        match teclas.key.as_str() {
            "=" | "+" => self.trocar_zoom(degrau(zoom, PASSO_DO_ZOOM), cx),
            "-" | "_" => self.trocar_zoom(degrau(zoom, PASSO_DO_ZOOM.recip()), cx),
            "0" => self.trocar_zoom(TAMANHO_REAL, cx),
            "9" => self.mostrar_inteira(cx),
            seta if !teclas.modifiers.platform => {
                if !self.andar_com_a_seta(seta, teclas.modifiers.shift, cx) {
                    return;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn andar_com_a_seta(&mut self, seta: &str, com_shift: bool, cx: &mut Context<Self>) -> bool {
        let (na_largura, na_altura) = self
            .enquadre
            .map_or((false, false), |enquadre| enquadre.passa_da_area());
        let largos = if com_shift { PASSOS_LARGOS } else { 1.0 };
        let passo = px(PASSO_DA_SETA * largos);
        let (anda, passo) = match seta {
            "left" => (na_largura, point(passo, Pixels::ZERO)),
            "right" => (na_largura, point(-passo, Pixels::ZERO)),
            "up" => (na_altura, point(Pixels::ZERO, passo)),
            "down" => (na_altura, point(Pixels::ZERO, -passo)),
            _ => (false, Point::default()),
        };
        if anda {
            self.mover(passo, cx);
        }
        anda
    }

    pub(super) fn apertar(
        &mut self,
        evento: &MouseDownEvent,
        _janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mao = Mao::Apertada(evento.position);
        cx.notify();
    }

    fn arrastar(&mut self, ponto: Point<Pixels>, cx: &mut Context<Self>) {
        let de = match self.mao {
            Mao::Solta => return,
            Mao::Apertada(de) => {
                let passo = ponto - de;
                if passo.x.abs().max(passo.y.abs()) < px(TREMOR) {
                    return;
                }
                de
            }
            Mao::Arrastando(de) => de,
        };
        self.mao = Mao::Arrastando(ponto);
        self.mover(ponto - de, cx);
        cx.notify();
    }

    fn largar(&mut self, cx: &mut Context<Self>) {
        self.mao = Mao::Solta;
        cx.notify();
    }

    fn soltar(&mut self, evento: &MouseUpEvent, cx: &mut Context<Self>) {
        let mao = std::mem::replace(&mut self.mao, Mao::Solta);
        cx.notify();
        if !matches!(mao, Mao::Apertada(_)) {
            return;
        }
        if evento.click_count == 2 {
            self.alternar(evento.position, cx);
        } else if let Some(ponto) = self.na_imagem(evento.position) {
            cx.emit(EventoDoVisor::Clicou(ponto));
        }
    }

    fn alternar(&mut self, ponto: Point<Pixels>, cx: &mut Context<Self>) {
        match self.zoom {
            Zoom::Inteira => self.aproximar(TAMANHO_REAL, ponto, cx),
            Zoom::Em(_) => self.mostrar_inteira(cx),
        }
    }
}

pub(super) fn ouvir_arrasto(visor: &Entity<Visor>, janela: &mut Window, cx: &App) {
    if visor.read(cx).mao == Mao::Solta {
        return;
    }
    let (arrastado, solto) = (visor.clone(), visor.clone());
    janela.on_mouse_event(move |evento: &MouseMoveEvent, fase, _, cx| {
        if fase.bubble() {
            arrastado.update(cx, |visor, cx| match evento.pressed_button {
                Some(MouseButton::Left) => visor.arrastar(evento.position, cx),
                _ => visor.largar(cx),
            });
        }
    });
    janela.on_mouse_event(move |evento: &MouseUpEvent, fase, _, cx| {
        if fase.bubble() && evento.button == MouseButton::Left {
            solto.update(cx, |visor, cx| visor.soltar(evento, cx));
        }
    });
}
