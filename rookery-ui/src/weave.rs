use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Styled,
    Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, duration, radius};

use crate::appearance::ComTema;
use crate::motion::bands::Celula;
use crate::motion::clock::{agora, na_batida, nascimento, no_proximo_quadro};
use crate::motion::curve::{andado, trecho};
use crate::motion::entrance::surgir;
use crate::motion::front::bayer;
use crate::motion::painting::{grade_de, pintar_celulas, pintar_liso};
use crate::motion::playback::{Deslize, Marcha};

const DEITADOS: (f32, f32) = (0.0, 0.5);
const EM_PE: (f32, f32) = (0.25, 0.75);
const ALISAR: (f32, f32) = (0.65, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fio {
    Nenhum,
    Deitado,
    EmPe,
    Liso,
}

fn chegou(posicao: usize, total: usize, pelo_comeco: bool, andado: f32) -> bool {
    let distancia = if pelo_comeco {
        posicao
    } else {
        total - 1 - posicao
    };
    (distancia as f32) < andado * total as f32
}

fn trama(celula: Celula, grade: (usize, usize), tempo: f32) -> Fio {
    let parte = |(comeco, fim)| andado(curve::EASE_OUT, trecho(tempo, comeco, fim));
    let Celula { coluna, linha } = celula;
    if bayer(coluna, linha) < parte(ALISAR) {
        return Fio::Liso;
    }
    let por_cima = (coluna + linha).is_multiple_of(2);
    let em_pe = coluna.is_multiple_of(2)
        && chegou(linha, grade.1, (coluna / 2).is_multiple_of(2), parte(EM_PE));
    let deitado = chegou(coluna, grade.0, linha.is_multiple_of(2), parte(DEITADOS));
    match (em_pe && por_cima, deitado) {
        (true, _) => Fio::EmPe,
        (false, true) => Fio::Deitado,
        (false, false) => Fio::Nenhum,
    }
}

#[derive(Clone, Copy)]
struct Cores {
    deitado: Color,
    em_pe: Color,
    liso: Color,
}

fn pintar(area: Bounds<Pixels>, raio: f32, tempo: f32, cores: Cores, janela: &mut Window) {
    if tempo >= 1.0 {
        return pintar_liso(area, raio, cores.liso, janela);
    }
    let grade = grade_de(area);
    for (fio, cor) in [
        (Fio::Deitado, cores.deitado),
        (Fio::EmPe, cores.em_pe),
        (Fio::Liso, cores.liso),
    ] {
        let acesa = |celula| trama(celula, grade, tempo) == fio;
        pintar_celulas(area, raio, cor, acesa, janela);
    }
}

#[derive(IntoElement)]
pub struct Tecer {
    id: ElementId,
    conteudo: AnyElement,
    raio: f32,
    fundo: Option<Color>,
}

impl Tecer {
    pub fn novo(id: impl Into<ElementId>, conteudo: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            conteudo: conteudo.into_any_element(),
            raio: radius::CONTROL,
            fundo: None,
        }
    }

    pub fn raio(mut self, raio: f32) -> Self {
        self.raio = raio;
        self
    }

    pub fn fundo(mut self, fundo: Color) -> Self {
        self.fundo = Some(fundo);
        self
    }
}

fn chegada_do_texto(nasceu: Option<Instant>, agora: Instant) -> f32 {
    nasceu.map_or(1.0, |nasceu| {
        Deslize::novo(duration::TEXT, nasceu + duration::CONTENT).andado(curve::EASE_OUT, agora)
    })
}

impl RenderOnce for Tecer {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let cores = Cores {
            deitado: tema.accent,
            em_pe: tema.accent_hover,
            liso: self.fundo.unwrap_or(tema.background.inset),
        };
        let nasceu = nascimento(self.id, janela, cx);
        let marcha = nasceu.map(|nasceu| Marcha::nova(duration::CONTENT, nasceu));
        let texto = chegada_do_texto(nasceu, agora(cx));
        if (f32::EPSILON..1.0).contains(&texto) {
            no_proximo_quadro(janela);
        }
        let raio = self.raio;
        let trama = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let agora = agora(cx);
                let tempo = marcha.map_or(1.0, |marcha| marcha.tempo(agora));
                pintar(area, raio, tempo, cores, janela);
                let da_trama = marcha.and_then(|marcha| marcha.proxima(agora));
                let do_texto = nasceu
                    .map(|nasceu| nasceu + duration::CONTENT + duration::BEAT)
                    .filter(|quando| *quando > agora);
                na_batida(da_trama.or(do_texto), janela, cx);
            },
        );
        div()
            .relative()
            .child(trama.absolute().inset(px(0.0)))
            .child(surgir(div().relative().child(self.conteudo), texto))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const GRADE: (usize, usize) = (40, 12);

    fn conta(tempo: f32, qual: Fio) -> usize {
        (0..GRADE.1)
            .flat_map(|linha| (0..GRADE.0).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| trama(*celula, GRADE, tempo) == qual)
            .count()
    }

    #[test]
    fn os_fios_entram_pelos_dois_lados_um_sim_um_nao() {
        let em = |coluna, linha| trama(Celula { coluna, linha }, GRADE, 0.05);
        assert_eq!((em(0, 0), em(39, 0)), (Fio::Deitado, Fio::Nenhum));
        assert_eq!((em(0, 1), em(39, 1)), (Fio::Nenhum, Fio::Deitado));
    }

    #[test]
    fn a_trama_cruza_e_vira_o_fundo_liso() {
        let meio = 0.62;
        assert!(conta(meio, Fio::EmPe) > 60 && conta(meio, Fio::Deitado) > 200);
        assert_eq!(conta(1.0, Fio::Liso), GRADE.0 * GRADE.1);
        assert_eq!(conta(0.0, Fio::Nenhum), GRADE.0 * GRADE.1);
    }
}
