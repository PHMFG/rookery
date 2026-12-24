use std::time::Duration;

use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, px, size,
};
use rookery_tokens::{Cor, altura, celula, curva, espaco, tempo, texto};

use crate::appearance::ComTema;
use crate::control::parte;
use crate::label::Texto;
use crate::motion::clock::esperando;
use crate::motion::curve::{andado, trecho};
use crate::motion::painting::pintar_liso;
use crate::motion::playback::{batidas, volta};
use crate::placeholder_card::{Demora, Paciencia};

const PECAS: usize = 3;
const LADO: f32 = 2.0 * celula::MOVIMENTO;
const ALTO: f32 = 4.0;
const METADE_DO_PULO: f32 = 0.45;

fn altura_da_peca(indice: usize, decorrido: Duration) -> f32 {
    let na_volta = volta(decorrido, tempo::ESPERA) as f32 / batidas(tempo::ESPERA) as f32;
    let no_pulo = na_volta * PECAS as f32 - indice as f32;
    if !(0.0..1.0).contains(&no_pulo) {
        return 0.0;
    }
    let sobe = andado(curva::FREADA, trecho(no_pulo, 0.0, METADE_DO_PULO));
    let desce = andado(
        curva::ARRANCADA,
        trecho(no_pulo, METADE_DO_PULO, 2.0 * METADE_DO_PULO),
    );
    ((sobe - desce) * ALTO).round()
}

#[derive(IntoElement)]
pub struct Trinado {
    id: ElementId,
    frase: SharedString,
    cores: [Cor; PECAS],
}

impl Trinado {
    pub fn novo(
        id: impl Into<ElementId>,
        frase: impl Into<SharedString>,
        cores: [Cor; PECAS],
    ) -> Self {
        Self {
            id: id.into(),
            frase: frase.into(),
            cores,
        }
    }
}

fn pintar(
    area: Bounds<Pixels>,
    cores: [Cor; PECAS],
    decorrido: Option<Duration>,
    janela: &mut Window,
) {
    for (indice, cor) in cores.into_iter().enumerate() {
        let subiu = decorrido.map_or(0.0, |decorrido| altura_da_peca(indice, decorrido));
        let origem = point(
            area.left() + px((LADO + espaco::E4) * indice as f32),
            area.bottom() - px(LADO + subiu * celula::MOVIMENTO),
        );
        let peca = Bounds::new(origem, size(px(LADO), px(LADO)));
        pintar_liso(peca, 0.0, cor, janela);
    }
}

impl RenderOnce for Trinado {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let paciencia = Demora::da(parte(&self.id, "demora"), janela, cx);
        let cores = self.cores;
        let largura = LADO * PECAS as f32 + espaco::E4 * (PECAS - 1) as f32;
        let pecas = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let decorrido = esperando(janela, cx);
                pintar(area, cores, decorrido, janela);
            },
        );
        let explica = paciencia == Paciencia::Explicar;
        div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(self.frase.clone())
            .flex()
            .items_center()
            .gap(px(espaco::E8))
            .h(px(altura::CONTROLE))
            .child(pecas.w(px(largura)).h(px(LADO + ALTO * celula::MOVIMENTO)))
            .children(explica.then(|| {
                Texto::novo(self.frase, texto::CORPO_MEDIO)
                    .mudo()
                    .cor(cx.tema().texto.medio)
            }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn alturas(batida: u32) -> [f32; PECAS] {
        std::array::from_fn(|indice| altura_da_peca(indice, tempo::BATIDA * batida))
    }

    #[test]
    fn pulam_uma_depois_da_outra() {
        assert_eq!(alturas(0), [0.0, 0.0, 0.0]);
        assert!(alturas(12)[0] >= ALTO - 1.0 && alturas(12)[1] == 0.0);
        assert!(alturas(40)[1] >= ALTO - 1.0 && alturas(40)[0] == 0.0);
        assert!(alturas(68)[2] >= ALTO - 1.0 && alturas(68)[1] == 0.0);
    }

    #[test]
    fn sobem_rapido_e_caem_ganhando_velocidade() {
        assert!(alturas(4)[0] >= 2.0);
        assert!(alturas(18)[0] >= ALTO - 1.0);
        assert_eq!(alturas(27)[0], 0.0);
    }
}
