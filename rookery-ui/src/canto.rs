use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, px, size,
};
use rookery_tokens::{Cor, altura, celula, curva, espaco, tempo, texto};

use crate::aparencia::ComTema;
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::curva::entre;
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::pintar_liso;
use crate::peca::parte;
use crate::texto::Texto;

const SUBIDA: Duration = Duration::from_millis(100);
const DESCIDA: Duration = tempo::DESLIZE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Som {
    Tocando,
    Parado,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Nota {
    de: f32,
    para: f32,
    marcha: Marcha,
}

impl Nota {
    fn volume(&self, agora: Instant) -> f32 {
        let curva = if self.para > self.de {
            curva::FREADA
        } else {
            curva::S
        };
        entre(self.de, self.para, self.marcha.andado(curva, agora))
    }

    fn ir(self, para: f32, agora: Instant) -> Self {
        if para == self.para {
            return self;
        }
        let de = self.volume(agora);
        let duracao = if para > de { SUBIDA } else { DESCIDA };
        Self {
            de,
            para,
            marcha: Marcha::nova(duracao, agora),
        }
    }
}

#[derive(Default)]
struct Coro {
    notas: Vec<Nota>,
}

impl Coro {
    fn cantar(&mut self, volumes: &[f32], agora: Instant) -> Vec<f32> {
        let paradas = volumes.iter().skip(self.notas.len()).map(|volume| Nota {
            de: *volume,
            para: *volume,
            marcha: Marcha::no_fim(SUBIDA, agora),
        });
        self.notas.extend(paradas.collect::<Vec<_>>());
        self.notas.truncate(volumes.len());
        for (nota, volume) in self.notas.iter_mut().zip(volumes) {
            *nota = nota.ir(*volume, agora);
        }
        self.notas.iter().map(|nota| nota.volume(agora)).collect()
    }

    fn proxima(&self, agora: Instant) -> Option<Instant> {
        self.notas
            .iter()
            .filter_map(|nota| nota.marcha.proxima(agora))
            .min()
    }
}

fn em_celulas(volume: f32, altura: f32) -> f32 {
    let cabem = (altura / celula::MOVIMENTO).floor();
    (volume.clamp(0.0, 1.0) * cabem).round().max(1.0)
}

fn pintar(area: Bounds<Pixels>, volumes: &[f32], cor: Cor, janela: &mut Window) {
    let passo = celula::MOVIMENTO + espaco::E2;
    for (indice, volume) in volumes.iter().enumerate() {
        let alta = px(em_celulas(*volume, f32::from(area.size.height)) * celula::MOVIMENTO);
        let origem = point(
            area.left() + px(passo * indice as f32),
            area.bottom() - alta,
        );
        let barra = Bounds::new(origem, size(px(celula::MOVIMENTO), alta));
        pintar_liso(barra, 0.0, cor, janela);
    }
}

#[derive(IntoElement)]
pub struct Canto {
    id: ElementId,
    nome: SharedString,
    volumes: Vec<f32>,
    som: Som,
    tempo: Option<SharedString>,
}

impl Canto {
    pub fn novo(
        id: impl Into<ElementId>,
        nome: impl Into<SharedString>,
        som: Som,
        volumes: impl IntoIterator<Item = f32>,
    ) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            volumes: volumes.into_iter().collect(),
            som,
            tempo: None,
        }
    }

    pub fn tempo(mut self, tempo: impl Into<SharedString>) -> Self {
        self.tempo = Some(tempo.into());
        self
    }
}

impl RenderOnce for Canto {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let coro = janela.use_keyed_state(parte(&self.id, "coro"), cx, |_, _| Coro::default());
        let fixo = self.som == Som::Parado || parado(cx);
        let volumes = self.volumes;
        let largura = volumes.len() as f32 * (celula::MOVIMENTO + espaco::E2);
        let barras = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                if fixo {
                    return pintar(area, &volumes, tema.texto_acento, janela);
                }
                let agora = agora(cx);
                let (atuais, proxima) = coro.update(cx, |coro, _| {
                    (coro.cantar(&volumes, agora), coro.proxima(agora))
                });
                pintar(area, &atuais, tema.texto_acento, janela);
                na_batida(proxima, janela, cx);
            },
        );
        let dito = self.tempo.clone().unwrap_or_else(|| {
            match self.som {
                Som::Tocando => "tocando",
                Som::Parado => "parado",
            }
            .into()
        });
        div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(self.nome)
            .aria_value(dito)
            .flex()
            .items_center()
            .gap(px(espaco::E8))
            .child(barras.w(px(largura)).h(px(altura::CONTROLE)))
            .children(
                self.tempo
                    .map(|tempo| Texto::novo(tempo, texto::ROTULO_PEQUENO).cor(tema.texto.medio)),
            )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sobe_rapido_e_desce_devagar() {
        let inicio = Instant::now();
        let mut coro = Coro::default();
        coro.cantar(&[0.0], inicio);
        coro.cantar(&[1.0], inicio);
        let alto = inicio + SUBIDA;
        assert_eq!(coro.cantar(&[1.0], alto), [1.0]);
        coro.cantar(&[0.0], alto);
        let descendo = coro.cantar(&[0.0], alto + SUBIDA)[0];
        assert!(descendo > 0.5, "{descendo}");
        assert_eq!(coro.cantar(&[0.0], alto + DESCIDA), [0.0]);
    }

    #[test]
    fn a_altura_e_de_celulas_inteiras_e_nunca_some() {
        assert_eq!(em_celulas(0.0, 28.0), 1.0);
        assert_eq!(em_celulas(0.5, 28.0), 4.0);
        assert_eq!(em_celulas(9.0, 28.0), 7.0);
    }
}
