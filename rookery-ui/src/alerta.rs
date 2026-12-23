use std::time::Instant;

use gpui::{App, IntoElement, ParentElement, SharedString, Styled, Window, canvas, div, px};
use rookery_tokens::{curva, espaco, tempo, texto};

use crate::aparencia::ComTema;
use crate::icone::Icone;
use crate::medida;
use crate::movimento::compasso::{agora, na_batida, no_proximo_quadro, parado};
use crate::movimento::contorno::Partida;
use crate::movimento::entrada::surgir;
use crate::movimento::marcha::{Deslize, Marcha};
use crate::movimento::pintura::{Traco, correr_traco};
use crate::texto::Texto;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Alerta {
    frase: Option<SharedString>,
    desde: Option<Instant>,
}

impl Alerta {
    pub fn trocar(&mut self, frase: Option<SharedString>, cx: &mut App) {
        let apareceu = frase.is_some() && self.frase.is_none();
        if apareceu {
            self.desde = (!parado(cx)).then(|| agora(cx));
        } else if frase.is_none() {
            self.desde = None;
        }
        self.frase = frase;
    }

    pub fn frase(&self) -> Option<SharedString> {
        self.frase.clone()
    }

    pub fn contorno(&self, raio: f32) -> Option<impl IntoElement + use<>> {
        self.frase.as_ref()?;
        let marcha = self.desde.map(|desde| Marcha::nova(tempo::AVISO, desde));
        let contorno = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let agora = agora(cx);
                let traco = Traco {
                    raio,
                    espessura: medida::ANEL,
                    cor: cx.tema().sinal.erro,
                };
                let andado = marcha.map_or(1.0, |marcha| marcha.andado(curva::FREADA, agora));
                correr_traco(area, &traco, Partida::LadoEsquerdo, andado, janela);
                na_batida(marcha.and_then(|marcha| marcha.proxima(agora)), janela, cx);
            },
        );
        Some(contorno.absolute().inset(px(0.0)))
    }

    pub fn legenda(&self, janela: &Window, cx: &App) -> Option<impl IntoElement + use<>> {
        let frase = self.frase.clone()?;
        let cor = cx.tema().sinal.erro;
        let agora = agora(cx);
        let entrada = self.desde.map(|desde| Deslize::novo(tempo::TEXTO, desde));
        let andado = entrada.map_or(1.0, |entrada| entrada.andado(curva::FREADA, agora));
        if andado < 1.0 {
            no_proximo_quadro(janela);
        }
        let linha = div()
            .flex()
            .gap(px(espaco::E4))
            .child(Icone::Aviso.no_tamanho(medida::ICONE_PEQUENO, cor))
            .child(
                Texto::novo(frase, texto::ROTULO_PEQUENO)
                    .id("erro")
                    .cor(cor),
            );
        Some(surgir(linha, andado))
    }
}
