use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, px,
};
use rookery_tokens::{Cor, celula};

use crate::aparencia::ComTema;
use crate::celulas::{bayer, pintar_fileira};

const COLUNAS: usize = 36;
const FILEIRAS: usize = 2;
const DESFEITAS: usize = 4;

#[derive(IntoElement)]
pub struct Progresso {
    id: ElementId,
    nome: SharedString,
    cheias: usize,
}

impl Progresso {
    pub fn novo(id: impl Into<ElementId>, nome: impl Into<SharedString>, fracao: f32) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            cheias: colunas_cheias(fracao),
        }
    }
}

fn colunas_cheias(fracao: f32) -> usize {
    (fracao.clamp(0.0, 1.0) * COLUNAS as f32).floor() as usize
}

fn acesa(coluna: usize, linha: usize, cheias: usize) -> bool {
    if cheias == COLUNAS {
        return true;
    }
    let falta = cheias.saturating_sub(coluna);
    let densidade = falta as f32 / (DESFEITAS + 1) as f32;
    bayer(coluna, linha) < densidade
}

fn pintar(area: Bounds<Pixels>, cheias: usize, cor: Cor, resto: Cor, janela: &mut Window) {
    for linha in 0..FILEIRAS {
        pintar_fileira(area, linha, COLUNAS, resto, |_| true, janela);
        pintar_fileira(
            area,
            linha,
            COLUNAS,
            cor,
            |coluna| acesa(coluna, linha, cheias),
            janela,
        );
    }
}

impl RenderOnce for Progresso {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let cheias = self.cheias;
        div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .aria_label(self.nome)
            .aria_numeric_value((cheias * 100 / COLUNAS) as f64)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(100.0)
            .flex_none()
            .w(px(celula::MOVIMENTO * COLUNAS as f32))
            .h(px(celula::MOVIMENTO * FILEIRAS as f32))
            .child(
                canvas(
                    |_, _, _| (),
                    move |area, (), janela, _| {
                        pintar(
                            area,
                            cheias,
                            tema.texto_acento,
                            tema.fundo.controle_hover,
                            janela,
                        );
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn acesas_na_fileira(cheias: usize) -> usize {
        (0..COLUNAS)
            .filter(|coluna| acesa(*coluna, 0, cheias))
            .count()
    }

    #[test]
    fn largura_cresce_de_celula_em_celula() {
        assert_eq!(colunas_cheias(0.5), 18);
        assert_eq!(colunas_cheias(0.51), 18);
        assert_eq!(colunas_cheias(7.0), COLUNAS);
        assert_eq!(colunas_cheias(f32::NAN), 0);
    }

    #[test]
    fn ponta_fica_desfeita_ate_fechar_em_cem() {
        assert!(acesas_na_fileira(20) < 20);
        assert!((0..16).all(|coluna| acesa(coluna, 0, 20)));
        assert_eq!(acesas_na_fileira(COLUNAS), COLUNAS);
        assert_eq!(acesas_na_fileira(0), 0);
    }
}
