use std::time::Instant;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Styled, Window, canvas, point, px,
    size,
};
use rookery_tokens::{altura, celula, curva, frente, raio, tempo, traco};

use crate::aparencia::{ComTema, glifo};
use crate::interruptor::Marcacao;
use crate::medida;
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::contorno::Partida;
use crate::movimento::frente::Avanco;
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::{
    Traco, correr_traco, grade_de, pintar_celulas, pintar_liso, pintar_traco, recortar,
};

const LADO_DO_GLIFO: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pouso {
    marcacao: Marcacao,
    marcha: Option<Marcha>,
}

impl Pouso {
    pub fn em_repouso(marcacao: Marcacao) -> Self {
        Self {
            marcacao,
            marcha: None,
        }
    }

    pub fn marcar(&mut self, marcacao: Marcacao, agora: Instant, parado: bool) {
        if marcacao != self.marcacao {
            let anima = marcacao != Marcacao::Vazia && !parado;
            self.marcha = anima.then(|| Marcha::nova(tempo::TROCA, agora));
            self.marcacao = marcacao;
        }
        self.marcha = self.marcha.filter(|marcha| !marcha.acabou(agora));
    }

    pub fn andado(&self, agora: Instant) -> f32 {
        self.marcha
            .map_or(1.0, |marcha| marcha.andado(curva::FREADA, agora))
    }

    pub fn proxima(&self, agora: Instant) -> Option<Instant> {
        self.marcha.and_then(|marcha| marcha.proxima(agora))
    }
}

pub(crate) fn pintar_caixa(
    area: Bounds<Pixels>,
    marcacao: Marcacao,
    andado: f32,
    janela: &mut Window,
    cx: &App,
) {
    let tema = cx.tema();
    let vazia = Traco {
        raio: raio::CELULA,
        espessura: traco::FINO,
        cor: tema.borda.forte,
    };
    if marcacao == Marcacao::Vazia {
        return pintar_traco(area, &vazia, janela);
    }
    let grade = grade_de(area);
    let meio = (grade.0 as f32 / 2.0, grade.1 as f32 / 2.0);
    let passou = Avanco::do_ponto(meio, frente::PEQUENA, andado).na(grade);
    if andado < 1.0 {
        pintar_traco(area, &vazia, janela);
    }
    pintar_celulas(area, raio::CELULA, tema.acento, passou, janela);
    let desenho = area.dilate(px((LADO_DO_GLIFO - altura::CHIP) / 2.0));
    let tracinho = Bounds::new(
        point(desenho.left(), area.center().y - px(celula::ICONE / 2.0)),
        size(px(LADO_DO_GLIFO), px(celula::ICONE)),
    );
    let (glifo, cor) = (glifo(cx), tema.sobre_acento);
    recortar(area, passou, janela, |janela| match marcacao {
        Marcacao::Vazia => {}
        Marcacao::Parcial => pintar_liso(tracinho, 0.0, cor, janela),
        Marcacao::Marcada => glifo.pintar(desenho, cor, janela),
    });
}

pub(crate) fn pintar_anel(
    peca: Bounds<Pixels>,
    raio_da_peca: f32,
    andado: f32,
    janela: &mut Window,
    cx: &App,
) {
    let fora = medida::ANEL + medida::FOLGA_DO_ANEL;
    let anel = Traco {
        raio: raio_da_peca + fora,
        espessura: medida::ANEL,
        cor: crate::peca::cor_do_anel(janela, cx),
    };
    let area = peca.dilate(px(fora));
    correr_traco(area, &anel, Partida::CantoDeCima, andado, janela);
}

#[derive(IntoElement)]
pub(crate) struct EscolhaDoCartao {
    id: ElementId,
    marcacao: Marcacao,
}

impl EscolhaDoCartao {
    pub fn nova(id: ElementId, escolhido: bool) -> Self {
        let marcacao = if escolhido {
            Marcacao::Marcada
        } else {
            Marcacao::Vazia
        };
        Self { id, marcacao }
    }
}

pub(crate) fn pintar_escolha(foto: Bounds<Pixels>, andado: f32, janela: &mut Window, cx: &App) {
    let recuo = px(medida::RECUO_DO_CANTO);
    let lado = px(altura::CHIP);
    let caixa = Bounds::new(foto.origin + point(recuo, recuo), size(lado, lado));
    pintar_anel(foto, raio::CONTROLE, andado, janela, cx);
    pintar_caixa(caixa, Marcacao::Marcada, andado, janela, cx);
}

impl RenderOnce for EscolhaDoCartao {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let marcacao = self.marcacao;
        let pouso = janela.use_keyed_state(self.id, cx, |_, _| Pouso::em_repouso(marcacao));
        canvas(
            |_, _, _| (),
            move |foto, (), janela, cx| {
                let (agora, parado) = (agora(cx), parado(cx));
                let (andado, proxima) = pouso.update(cx, |pouso, _| {
                    pouso.marcar(marcacao, agora, parado);
                    (pouso.andado(agora), pouso.proxima(agora))
                });
                if marcacao == Marcacao::Marcada {
                    pintar_escolha(foto, andado, janela, cx);
                }
                na_batida(proxima, janela, cx);
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

#[derive(IntoElement)]
pub(crate) struct Caixa {
    id: ElementId,
    marcacao: Marcacao,
}

impl Caixa {
    pub fn nova(id: ElementId, marcacao: Marcacao) -> Self {
        Self { id, marcacao }
    }
}

impl RenderOnce for Caixa {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let marcacao = self.marcacao;
        let pouso = janela.use_keyed_state(self.id, cx, |_, _| Pouso::em_repouso(marcacao));
        canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let (agora, parado) = (agora(cx), parado(cx));
                let (andado, proxima) = pouso.update(cx, |pouso, _| {
                    pouso.marcar(marcacao, agora, parado);
                    (pouso.andado(agora), pouso.proxima(agora))
                });
                pintar_caixa(area, marcacao, andado, janela, cx);
                na_batida(proxima, janela, cx);
            },
        )
        .flex_none()
        .size(px(altura::CHIP))
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::movimento::faixas::Celula;

    #[test]
    fn marcar_anda_e_desmarcar_some_de_uma_vez() {
        let inicio = Instant::now();
        let mut pouso = Pouso::em_repouso(Marcacao::Vazia);
        pouso.marcar(Marcacao::Marcada, inicio, false);
        assert!(pouso.andado(inicio) < 1.0);
        assert!(pouso.proxima(inicio).is_some());
        pouso.marcar(Marcacao::Vazia, inicio, false);
        assert_eq!((pouso.andado(inicio), pouso.proxima(inicio)), (1.0, None));
    }

    #[test]
    fn com_movimento_reduzido_a_marca_aparece_pronta() {
        let inicio = Instant::now();
        let mut pouso = Pouso::em_repouso(Marcacao::Vazia);
        pouso.marcar(Marcacao::Marcada, inicio, true);
        assert_eq!((pouso.andado(inicio), pouso.proxima(inicio)), (1.0, None));
    }

    #[test]
    fn a_celula_do_meio_acende_antes_do_canto() {
        let passou = Avanco::do_ponto((2.5, 2.5), frente::PEQUENA, 0.35).na((5, 5));
        let em = |coluna, linha| passou(Celula { coluna, linha });
        assert!(em(2, 2));
        assert!(!em(0, 0) && !em(4, 4));
    }
}
