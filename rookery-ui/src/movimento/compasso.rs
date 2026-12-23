use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, ElementId, EntityId, Global, Window, WindowId};

use crate::movimento::marcha::Repeticao;
use crate::movimento::sistema;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Movimento {
    #[default]
    DoSistema,
    Completo,
    Reduzido,
}

#[derive(Default)]
struct Compasso {
    movimento: Movimento,
    marcados: RefCell<HashMap<(WindowId, EntityId), Instant>>,
    esperas: RefCell<HashMap<WindowId, Repeticao>>,
}

impl Global for Compasso {}

pub(crate) fn ligar(cx: &mut App) {
    cx.set_global(Compasso::default());
    conferir(cx);
}

pub fn trocar_movimento(cx: &mut App, movimento: Movimento) {
    cx.global_mut::<Compasso>().movimento = movimento;
    conferir(cx);
}

fn conferir(cx: &mut App) {
    let reduzir = match cx.global::<Compasso>().movimento {
        Movimento::DoSistema => sistema::reduz_movimento(),
        Movimento::Completo => false,
        Movimento::Reduzido => true,
    };
    cx.set_reduce_motion(reduzir);
}

pub(crate) fn parado(cx: &mut App) -> bool {
    conferir(cx);
    cx.reduce_motion()
}

pub(crate) fn agora(cx: &App) -> Instant {
    cx.background_executor().now()
}

pub(crate) fn nascimento(id: ElementId, janela: &mut Window, cx: &mut App) -> Option<Instant> {
    *janela
        .use_keyed_state(id, cx, |_, cx| (!parado(cx)).then(|| agora(cx)))
        .read(cx)
}

pub(crate) fn no_proximo_quadro(janela: &Window) {
    janela.request_animation_frame();
}

pub(crate) fn na_batida(quando: Option<Instant>, janela: &mut Window, cx: &App) {
    let Some(quando) = quando else {
        return;
    };
    let chave = (janela.window_handle().window_id(), janela.current_view());
    let mut marcados = cx.global::<Compasso>().marcados.borrow_mut();
    match marcados.get_mut(&chave) {
        Some(marcado) => *marcado = quando.min(*marcado),
        None => {
            marcados.insert(chave, quando);
            esperar(chave, janela);
        }
    }
}

pub(crate) fn esperando(janela: &mut Window, cx: &mut App) -> Option<Duration> {
    if parado(cx) {
        return None;
    }
    let agora = agora(cx);
    let (decorrido, proxima) = {
        let mut esperas = cx.global::<Compasso>().esperas.borrow_mut();
        let espera = esperas
            .entry(janela.window_handle().window_id())
            .or_default();
        if janela.is_window_active() {
            espera.seguir(agora);
        } else {
            espera.parar(agora);
        }
        (espera.decorrido(agora), espera.proxima(agora))
    };
    na_batida(proxima, janela, cx);
    Some(decorrido)
}

fn esperar(chave: (WindowId, EntityId), janela: &Window) {
    janela.on_next_frame(move |janela, cx| {
        let agora = agora(cx);
        let mut marcados = cx.global::<Compasso>().marcados.borrow_mut();
        let chegou = marcados.get(&chave).is_none_or(|quando| *quando <= agora);
        if chegou {
            marcados.remove(&chave);
            drop(marcados);
            cx.notify(chave.1);
        } else {
            drop(marcados);
            esperar(chave, janela);
        }
    });
}
