use std::f32::consts::{PI, TAU};

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, canvas,
    div, point, px,
};
use rookery_tokens::{Cor, celula, curva, tempo, texto};

use crate::aparencia::{ComTema, Revoada, com_estilo, glifo, revoada, tinta};
use crate::glifo::Glifo;
use crate::movimento::compasso::{agora, na_batida, no_proximo_quadro};
use crate::movimento::curva::andado;
use crate::movimento::marcha::fracao;
use crate::movimento::pintura::pintar_celula;
use crate::palco::marcar_glifo;

const LADO: f32 = 5.0;
const ALTURA_DO_VOO: f32 = 1.4;

fn lugar_no_ar(de: (usize, usize), para: (usize, usize), andado: f32) -> (f32, f32) {
    let meio = (LADO - 1.0) / 2.0;
    let entre = |de: usize, para: usize| de as f32 + (para as f32 - de as f32) * andado - meio;
    let (x, y) = (entre(de.0, para.0), entre(de.1, para.1));
    let (seno, cosseno) = (TAU * andado).sin_cos();
    let abertura = 1.0 + ALTURA_DO_VOO * (PI * andado).sin();
    (
        meio + (x * cosseno - y * seno) * abertura,
        meio + (x * seno + y * cosseno) * abertura,
    )
}

fn celulas_no_ar(antes: Glifo, depois: Glifo, andado: f32) -> Vec<(f32, f32)> {
    let (de, para): (Vec<_>, Vec<_>) = (antes.cheias().collect(), depois.cheias().collect());
    if de.is_empty() || para.is_empty() {
        return Vec::new();
    }
    (0..de.len().max(para.len()))
        .map(|numero| lugar_no_ar(de[numero % de.len()], para[numero % para.len()], andado))
        .collect()
}

#[derive(IntoElement)]
pub(crate) struct GlifoDaPlaca {
    cor: Cor,
}

impl GlifoDaPlaca {
    pub fn novo(cor: Cor) -> Self {
        Self { cor }
    }
}

impl RenderOnce for GlifoDaPlaca {
    fn render(self, _janela: &mut Window, _cx: &mut App) -> impl IntoElement {
        let cor = self.cor;
        canvas(
            |area, janela, cx| marcar_glifo(area.center(), janela, cx),
            move |area, (), janela, cx| {
                let Some(revoada) = revoada(cx) else {
                    return glifo(cx).pintar(area, cor, janela);
                };
                let andado = revoada.marcha.andado(curva::S, agora(cx));
                let passo = |celulas: f32| px(celulas.round() * celula::MOVIMENTO);
                for (x, y) in celulas_no_ar(revoada.glifo_antes, glifo(cx), andado) {
                    pintar_celula(area.origin + point(passo(x), passo(y)), cor, janela);
                }
                na_batida(revoada.marcha.proxima(agora(cx)), janela, cx);
            },
        )
        .flex_none()
        .size(px(celula::MOVIMENTO * LADO))
    }
}

struct Nomes {
    atual: SharedString,
    antes: Option<SharedString>,
}

fn opacidade_do_nome(revoada: &Revoada, cx: &App) -> (bool, f32) {
    let passou = agora(cx).saturating_duration_since(revoada.marcha.fim() - tempo::TRAVESSIA);
    let saindo = 1.0 - andado(curva::FREADA, fracao(passou, tempo::TEXTO));
    if saindo > 0.0 {
        return (true, saindo);
    }
    let espera = tempo::TRAVESSIA.saturating_sub(tempo::TEXTO);
    let entrando = fracao(passou.saturating_sub(espera), tempo::TEXTO);
    (false, andado(curva::FREADA, entrando))
}

#[derive(IntoElement)]
pub(crate) struct NomeDaPlaca {
    id: ElementId,
    nome: SharedString,
}

impl NomeDaPlaca {
    pub fn novo(id: ElementId, nome: SharedString) -> Self {
        Self { id, nome }
    }
}

impl RenderOnce for NomeDaPlaca {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let nome = self.nome;
        let nomes = janela.use_keyed_state(self.id, cx, |_, _| Nomes {
            atual: nome.clone(),
            antes: None,
        });
        let antes = nomes.update(cx, |nomes, _| {
            if nomes.atual != nome {
                nomes.antes = Some(std::mem::replace(&mut nomes.atual, nome.clone()));
            }
            nomes.antes.clone()
        });
        let (nome, opacidade) = match (revoada(cx), antes) {
            (Some(revoada), Some(antes)) => {
                no_proximo_quadro(janela);
                let (saindo, opacidade) = opacidade_do_nome(&revoada, cx);
                (if saindo { antes } else { nome }, opacidade)
            }
            (Some(_), None) | (None, _) => (nome, 1.0),
        };
        com_estilo(div(), texto::MARCA_PEQUENA)
            .opacity(opacidade)
            .text_color(tinta(cx.tema().sobre_acento))
            .child(nome)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const DE: Glifo = Glifo::novo([0b11111, 0b10001, 0b10101, 0b10001, 0b11111]);
    const PARA: Glifo = Glifo::novo([0b10101, 0b01010, 0b10101, 0b01010, 0b10101]);

    fn pousadas(andado: f32) -> Vec<(usize, usize)> {
        let mut celulas: Vec<_> = celulas_no_ar(DE, PARA, andado)
            .into_iter()
            .map(|(x, y)| (x.round() as usize, y.round() as usize))
            .collect();
        celulas.sort_unstable();
        celulas.dedup();
        celulas
    }

    fn cheias(glifo: Glifo) -> Vec<(usize, usize)> {
        let mut cheias: Vec<_> = glifo.cheias().collect();
        cheias.sort_unstable();
        cheias
    }

    #[test]
    fn sai_como_um_glifo_e_pousa_como_o_outro() {
        assert_eq!(DE.cheias().count(), 17);
        assert_eq!(pousadas(0.0), cheias(DE));
        assert_eq!(pousadas(1.0), cheias(PARA));
    }

    #[test]
    fn no_meio_do_voo_as_celulas_se_afastam() {
        let longe = |andado| {
            celulas_no_ar(DE, PARA, andado)
                .into_iter()
                .map(|(x, y)| (x - 2.0).hypot(y - 2.0))
                .fold(0.0, f32::max)
        };
        assert!(longe(0.5) > 1.5 * longe(0.0));
    }
}
