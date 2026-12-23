use std::time::Instant;

use gpui::{
    App, Bounds, ClipboardItem, ElementId, Entity, IntoElement, Pixels, SharedString, Styled, Task,
    Window, canvas,
};
use rookery_tokens::{Cor, celula, curva, tempo};

use crate::camada::{Camada, Posicao, suspender};
use crate::desdobra::Desdobra;
use crate::dica::balao;
use crate::medida;
use crate::movimento::compasso::{agora, na_batida, no_proximo_quadro, parado};
use crate::movimento::curva::{andado, trecho};
use crate::movimento::entrada::surgir;
use crate::movimento::faixas::Celula;
use crate::movimento::frente::bayer;
use crate::movimento::marcha::{Deslize, Marcha};
use crate::movimento::pintura::{grade_de, pintar_celulas};

const ALCANCE: usize = 6;
const ENTRE_CONTORNOS: f32 = 0.2;
const COMECA_A_PERDER: f32 = 0.35;
const FOLGA: f32 = ALCANCE as f32 * celula::MOVIMENTO;

#[derive(Default)]
pub(crate) struct Copia {
    feita: Option<Instant>,
    com_eco: bool,
    _some: Option<Task<()>>,
}

impl Copia {
    pub fn feita(&self) -> bool {
        self.feita.is_some()
    }

    pub fn da(id: ElementId, janela: &mut Window, cx: &mut App) -> Entity<Self> {
        janela.use_keyed_state(id, cx, |_, _| Self::default())
    }
}

pub(crate) fn copiar(copia: &Entity<Copia>, valor: &SharedString, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(valor.to_string()));
    let (agora, com_eco) = (agora(cx), !parado(cx));
    copia.update(cx, |copia, cx| {
        let some = cx.spawn(async move |copia, cx| {
            cx.background_executor().timer(medida::COPIADO).await;
            let _peca_saiu = copia.update(cx, |copia, cx| {
                *copia = Copia::default();
                cx.notify();
            });
        });
        *copia = Copia {
            feita: Some(agora),
            com_eco,
            _some: Some(some),
        };
        cx.notify();
    });
}

fn no_contorno(celula: Celula, grade: (usize, usize), tempo: f32) -> bool {
    let borda = |posicao: usize, total: usize| posicao.min(total.saturating_sub(1 + posicao));
    let da_beira = borda(celula.coluna, grade.0).min(borda(celula.linha, grade.1));
    if da_beira >= ALCANCE {
        return false;
    }
    let distancia = ALCANCE - da_beira;
    [0.0, ENTRE_CONTORNOS].into_iter().any(|atraso| {
        let parte = trecho(tempo, atraso, 1.0 - ENTRE_CONTORNOS + atraso);
        let onde = (andado(curva::FREADA, parte) * ALCANCE as f32).ceil() as usize;
        let perdidas = trecho(parte, COMECA_A_PERDER, 1.0);
        parte > 0.0 && distancia == onde && bayer(celula.coluna, celula.linha) >= perdidas
    })
}

fn pintar(area: Bounds<Pixels>, marcha: Marcha, cor: Cor, janela: &mut Window, cx: &App) {
    let agora = agora(cx);
    if marcha.acabou(agora) {
        return;
    }
    let (grade, tempo) = (grade_de(area), marcha.tempo(agora));
    pintar_celulas(
        area,
        0.0,
        cor,
        |celula| no_contorno(celula, grade, tempo),
        janela,
    );
    na_batida(marcha.proxima(agora), janela, cx);
}

pub(crate) fn resposta(
    copia: &Entity<Copia>,
    cor: Cor,
    janela: &Window,
    cx: &App,
) -> Vec<impl IntoElement + use<>> {
    let copia = copia.read(cx);
    let Some(feita) = copia.feita else {
        return Vec::new();
    };
    let chegada = if copia.com_eco {
        Deslize::novo(tempo::TEXTO, feita).andado(curva::FREADA, agora(cx))
    } else {
        1.0
    };
    if chegada < 1.0 {
        no_proximo_quadro(janela);
    }
    let dica = suspender(
        surgir(
            balao("Copiado".into(), None, Desdobra::pronta(), cx),
            chegada,
        ),
        Posicao::Abaixo,
        Camada::Aviso,
    );
    let eco = copia.com_eco.then(|| {
        let marcha = Marcha::nova(tempo::CONTEUDO, feita);
        let contornos = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| pintar(area, marcha, cor, janela, cx),
        );
        suspender(
            contornos.size_full(),
            Posicao::EmVolta(FOLGA),
            Camada::Aviso,
        )
    });
    eco.into_iter().chain([dica]).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    const GRADE: (usize, usize) = (17, 17);

    fn acesas(tempo: f32) -> Vec<Celula> {
        (0..GRADE.1)
            .flat_map(|linha| (0..GRADE.0).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| no_contorno(*celula, GRADE, tempo))
            .collect()
    }

    #[test]
    fn os_contornos_saem_da_amostra_e_somem_antes_do_fim() {
        assert!(acesas(0.0).is_empty());
        assert!(!acesas(0.1).is_empty());
        assert!(acesas(1.0).is_empty());
        for parte in 0..=20 {
            assert!(acesas(parte as f32 / 20.0).iter().all(|celula| {
                !(6..11).contains(&celula.coluna) || !(6..11).contains(&celula.linha)
            }));
        }
    }

    #[test]
    fn no_meio_ha_dois_contornos() {
        let meio = acesas(0.35);
        let distancias: std::collections::BTreeSet<usize> = meio
            .iter()
            .map(|celula| {
                let borda = |posicao: usize| posicao.min(16 - posicao);
                borda(celula.coluna).min(borda(celula.linha))
            })
            .collect();
        assert_eq!(distancias.len(), 2);
    }
}
