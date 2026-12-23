use std::time::Instant;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, div, px,
};
use rookery_tokens::{celula, curva};

use crate::aparencia::ComTema;
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::curva::entre;
use crate::movimento::faixas::Celula;
use crate::movimento::frente::bayer;
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::{pintar_celulas, pintar_liso};
use crate::peca::parte;

const COLUNAS: usize = 36;
const FILEIRAS: usize = 2;
const DESFEITAS: usize = 4;
const BATIDAS_DO_AVANCO: u32 = 18;

#[derive(IntoElement)]
pub struct Progresso {
    id: ElementId,
    nome: SharedString,
    fracao: f32,
}

impl Progresso {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, fracao: f32) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            fracao: em_colunas(fracao),
        }
    }
}

struct Voo {
    de: f32,
    para: f32,
    marcha: Option<Marcha>,
}

impl Voo {
    fn parado_em(colunas: f32) -> Self {
        Self {
            de: colunas,
            para: colunas,
            marcha: None,
        }
    }

    fn ir(&mut self, para: f32, agora: Instant, parado: bool) {
        if parado {
            *self = Self::parado_em(para);
        } else if para != self.para {
            *self = Self {
                de: self.colunas(agora),
                para,
                marcha: Some(Marcha::de_batidas(BATIDAS_DO_AVANCO, agora)),
            };
        }
        self.marcha = self.marcha.filter(|marcha| !marcha.acabou(agora));
    }

    fn colunas(&self, agora: Instant) -> f32 {
        self.marcha.map_or(self.para, |marcha| {
            entre(self.de, self.para, marcha.andado(curva::FREADA, agora))
        })
    }

    fn ponta(&self, agora: Instant, parado: bool) -> Ponta {
        let cheias = self.colunas(agora).floor() as usize;
        if parado || (cheias == COLUNAS && self.marcha.is_none()) {
            Ponta::Fechada(cheias)
        } else {
            Ponta::Desfeita(cheias)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ponta {
    Fechada(usize),
    Desfeita(usize),
}

fn em_colunas(fracao: f32) -> f32 {
    let fracao = if fracao.is_nan() { 0.0 } else { fracao };
    (fracao.clamp(0.0, 1.0) * COLUNAS as f32).floor()
}

impl Ponta {
    fn acesa(self, celula: Celula) -> bool {
        match self {
            Self::Fechada(cheias) => celula.coluna < cheias,
            Self::Desfeita(cheias) => {
                let falta = cheias.saturating_sub(celula.coluna);
                let densidade = falta as f32 / (DESFEITAS + 1) as f32;
                bayer(celula.coluna, celula.linha) < densidade
            }
        }
    }
}

impl RenderOnce for Progresso {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let para = self.fracao;
        let voo = janela.use_keyed_state(parte(&self.id, "voo"), cx, |_, _| Voo::parado_em(para));
        div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .aria_label(self.nome)
            .aria_numeric_value(f64::from(para * 100.0 / COLUNAS as f32).floor())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(100.0)
            .flex_none()
            .w(px(celula::MOVIMENTO * COLUNAS as f32))
            .h(px(celula::MOVIMENTO * FILEIRAS as f32))
            .child(
                canvas(
                    |_, _, _| (),
                    move |area, (), janela, cx| {
                        let (agora, parado) = (agora(cx), parado(cx));
                        let (ponta, proxima) = voo.update(cx, |voo, _| {
                            voo.ir(para, agora, parado);
                            let proxima = voo.marcha.and_then(|marcha| marcha.proxima(agora));
                            (voo.ponta(agora, parado), proxima)
                        });
                        pintar_liso(area, 0.0, tema.fundo.controle_hover, janela);
                        let acesa = |celula| ponta.acesa(celula);
                        pintar_celulas(area, 0.0, tema.texto_acento, acesa, janela);
                        na_batida(proxima, janela, cx);
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod testes {
    use rookery_tokens::tempo;

    use super::*;

    fn na_fileira(ponta: Ponta) -> usize {
        (0..COLUNAS)
            .filter(|coluna| {
                ponta.acesa(Celula {
                    coluna: *coluna,
                    linha: 0,
                })
            })
            .count()
    }

    #[test]
    fn largura_cresce_de_celula_em_celula() {
        assert_eq!(em_colunas(0.5), 18.0);
        assert_eq!(em_colunas(0.51), 18.0);
        assert_eq!(em_colunas(7.0), COLUNAS as f32);
        assert_eq!(em_colunas(f32::NAN), 0.0);
    }

    #[test]
    fn ponta_fica_desfeita_ate_fechar_em_cem() {
        let agora = Instant::now();
        let ponta = |colunas| Voo::parado_em(colunas).ponta(agora, false);
        assert!(na_fileira(ponta(20.0)) < 20);
        assert!(ponta(20.0).acesa(Celula {
            coluna: 15,
            linha: 1
        }));
        assert_eq!(na_fileira(ponta(COLUNAS as f32)), COLUNAS);
        assert_eq!(na_fileira(ponta(0.0)), 0);
    }

    #[test]
    fn a_ponta_corre_ate_o_novo_valor_em_dezoito_batidas() {
        let inicio = Instant::now();
        let mut voo = Voo::parado_em(4.0);
        voo.ir(24.0, inicio, false);
        let em = |batida| voo.colunas(inicio + tempo::BATIDA * batida);
        assert!(em(0) > 4.0 && em(5) > 16.0 && em(16) < 24.0);
        assert_eq!(em(17), 24.0);
    }

    #[test]
    fn com_movimento_reduzido_a_ponta_nao_se_desfaz() {
        let agora = Instant::now();
        let mut voo = Voo::parado_em(4.0);
        voo.ir(20.0, agora, true);
        assert_eq!(voo.ponta(agora, true), Ponta::Fechada(20));
    }
}
