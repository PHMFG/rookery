use std::time::Instant;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Styled, Window, canvas, div, px,
};
use rookery_tokens::{curve, duration, space};

use crate::motion::clock::{agora, no_proximo_quadro, parado};
use crate::motion::curve::{andado, entre};
use crate::motion::playback::fracao;

const MAIOR_ANIMADO: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dobra {
    Aberta,
    Fechada,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Passeio {
    de: f32,
    desde: Instant,
}

struct Galho {
    dobra: Dobra,
    passeio: Option<Passeio>,
    altura: Option<Pixels>,
}

impl Dobra {
    pub fn outra(self) -> Self {
        match self {
            Self::Aberta => Self::Fechada,
            Self::Fechada => Self::Aberta,
        }
    }

    fn fim(self) -> f32 {
        match self {
            Self::Aberta => 1.0,
            Self::Fechada => 0.0,
        }
    }
}

impl Galho {
    fn tempo(&self, agora: Instant) -> f32 {
        let fim = self.dobra.fim();
        let Some(passeio) = self.passeio else {
            return fim;
        };
        let passou = fracao(
            agora.saturating_duration_since(passeio.desde),
            duration::SWAP,
        );
        match self.dobra {
            Dobra::Aberta => (passeio.de + passou).min(fim),
            Dobra::Fechada => (passeio.de - passou).max(fim),
        }
    }

    fn dobrar(&mut self, dobra: Dobra, agora: Instant, parado: bool) {
        if dobra != self.dobra {
            let de = self.tempo(agora);
            self.dobra = dobra;
            self.passeio = (!parado).then_some(Passeio { de, desde: agora });
        }
        if self.altura.is_some() && self.tempo(agora) == self.dobra.fim() {
            self.passeio = None;
        }
    }

    fn medida(&mut self, altura: Pixels, agora: Instant) {
        if self.altura.is_none()
            && let Some(passeio) = &mut self.passeio
        {
            passeio.desde = agora;
        }
        self.altura = Some(altura);
    }

    fn altura(&self, agora: Instant) -> f32 {
        let natural = self.altura.map_or(0.0, f32::from);
        entre(0.0, natural, andado(curve::SPRING, self.tempo(agora)))
    }
}

fn chegada_do_filho(indice: usize, total: usize, aberto: f32) -> f32 {
    (aberto * total as f32 - indice as f32).clamp(0.0, 1.0)
}

#[derive(IntoElement)]
pub struct Ramo {
    id: ElementId,
    dobra: Dobra,
    filhos: Vec<AnyElement>,
}

impl Ramo {
    pub fn novo(id: impl Into<ElementId>, dobra: Dobra) -> Self {
        Self {
            id: id.into(),
            dobra,
            filhos: Vec::new(),
        }
    }
}

impl ParentElement for Ramo {
    fn extend(&mut self, elementos: impl IntoIterator<Item = AnyElement>) {
        self.filhos.extend(elementos);
    }
}

impl RenderOnce for Ramo {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let (dobra, total) = (self.dobra, self.filhos.len());
        let galho = janela.use_keyed_state(self.id.clone(), cx, |_, _| Galho {
            dobra,
            passeio: None,
            altura: None,
        });
        let agora = agora(cx);
        let parado = parado(cx) || total > MAIOR_ANIMADO;
        let (altura, natural) = galho.update(cx, |galho, _| {
            galho.dobrar(dobra, agora, parado);
            let andando = galho.passeio.is_some();
            (
                andando.then(|| galho.altura(agora)),
                galho.altura.map_or(0.0, f32::from),
            )
        });
        let raiz = div().id(self.id).w_full();
        if altura.is_none() && dobra == Dobra::Fechada {
            return raiz;
        }
        let medir = canvas(
            move |area, _, cx| {
                galho.update(cx, |galho, _| galho.medida(area.size.height, agora));
            },
            |_, (), _, _| {},
        );
        let coluna = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(space::S2))
            .child(medir.absolute().inset(px(0.0)));
        let Some(altura) = altura else {
            return raiz.child(coluna.children(self.filhos));
        };
        no_proximo_quadro(janela);
        let aberto = if natural > 0.0 { altura / natural } else { 0.0 };
        let filhos = self.filhos.into_iter().enumerate().map(|(indice, filho)| {
            div()
                .opacity(chegada_do_filho(indice, total, aberto))
                .child(filho)
        });
        raiz.relative()
            .overflow_hidden()
            .h(px(altura.max(0.0)))
            .child(coluna.absolute().top_0().left_0().children(filhos))
    }
}

#[cfg(test)]
mod testes {
    use std::time::Duration;

    use super::*;

    fn aberto_com(altura: f32, inicio: Instant) -> Galho {
        let mut galho = Galho {
            dobra: Dobra::Fechada,
            passeio: None,
            altura: None,
        };
        galho.dobrar(Dobra::Aberta, inicio, false);
        galho.medida(px(altura), inicio);
        galho
    }

    #[test]
    fn as_linhas_de_baixo_passam_um_pouco_do_ponto_e_voltam() {
        let inicio = Instant::now();
        let galho = aberto_com(90.0, inicio);
        let em = |ms| galho.altura(inicio + Duration::from_millis(ms));
        assert_eq!(em(0), 0.0);
        assert!((0..47).any(|passo| em(passo * 10) > 92.0));
        assert_eq!(em(467), 90.0);
    }

    #[test]
    fn fechar_no_meio_volta_de_onde_estava() {
        let inicio = Instant::now();
        let mut galho = aberto_com(90.0, inicio);
        let meio = inicio + Duration::from_millis(120);
        let antes = galho.altura(meio);
        galho.dobrar(Dobra::Fechada, meio, false);
        assert!((galho.altura(meio) - antes).abs() < 0.01);
        assert_eq!(galho.altura(meio + Duration::from_millis(121)), 0.0);
    }

    #[test]
    fn o_filho_entra_quando_ha_espaco_para_ele() {
        assert_eq!(chegada_do_filho(0, 3, 0.0), 0.0);
        assert_eq!(chegada_do_filho(0, 3, 0.34), 1.0);
        assert_eq!(chegada_do_filho(2, 3, 0.6), 0.0);
        assert_eq!(chegada_do_filho(2, 3, 1.05), 1.0);
    }
}
