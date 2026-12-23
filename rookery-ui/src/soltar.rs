use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, DragMoveEvent, ElementId, ExternalPaths, InteractiveElement,
    IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, Window, canvas, div, point, px,
};
use rookery_tokens::{Cor, celula, raio};

use crate::aparencia::ComTema;
use crate::celulas::pintar_fileira;
use crate::navegacao::AoSoltar;
use crate::peca::parte;

const CELULAS_DE_RESPIRO: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Espera {
    Vazia,
    ComArquivo,
}

#[derive(IntoElement)]
pub struct AreaDeSoltar {
    id: ElementId,
    nome: SharedString,
    conteudo: Vec<AnyElement>,
    ao_soltar: Option<AoSoltar>,
}

impl AreaDeSoltar {
    pub fn nova(id: impl Into<ElementId>, nome: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            conteudo: Vec::new(),
            ao_soltar: None,
        }
    }

    pub fn ao_soltar(mut self, acao: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.ao_soltar = Some(Box::new(acao));
        self
    }
}

impl ParentElement for AreaDeSoltar {
    fn extend(&mut self, elementos: impl IntoIterator<Item = AnyElement>) {
        self.conteudo.extend(elementos);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grade {
    colunas: usize,
    linhas: usize,
}

impl Grade {
    fn de(area: Bounds<Pixels>) -> Self {
        let quantas = |tamanho: Pixels| {
            let cabem = (f32::from(tamanho) / celula::MOVIMENTO).floor() as usize;
            cabem - usize::from(cabem.is_multiple_of(2) && cabem > 0)
        };
        Self {
            colunas: quantas(area.size.width),
            linhas: quantas(area.size.height),
        }
    }

    fn area(self, dentro_de: Bounds<Pixels>) -> Bounds<Pixels> {
        let sobra = |tamanho: Pixels, quantas: usize| {
            ((tamanho - px(celula::MOVIMENTO * quantas as f32)) / 2.0).floor()
        };
        let origem = dentro_de.origin
            + point(
                sobra(dentro_de.size.width, self.colunas),
                sobra(dentro_de.size.height, self.linhas),
            );
        Bounds::new(origem, dentro_de.size)
    }

    fn dentro_da_curva(self, coluna: f32, linha: f32) -> bool {
        let raio = raio::PAINEL / celula::MOVIMENTO;
        let falta = |posicao: f32, total: usize| {
            let centro = posicao + 0.5;
            (raio - centro).max(centro - (total as f32 - raio)).max(0.0)
        };
        falta(coluna, self.colunas).hypot(falta(linha, self.linhas)) <= raio
    }

    fn na_borda(self, coluna: f32, linha: f32) -> bool {
        let vizinhas = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
        self.dentro_da_curva(coluna, linha)
            && vizinhas
                .iter()
                .any(|(x, y)| !self.dentro_da_curva(coluna + x, linha + y))
    }

    fn acesa(self, coluna: usize, linha: usize, espera: Espera) -> bool {
        let no_tracejado = (coluna + linha).is_multiple_of(2);
        (espera == Espera::ComArquivo || no_tracejado) && self.na_borda(coluna as f32, linha as f32)
    }
}

fn pintar(area: Bounds<Pixels>, espera: Espera, cor: Cor, janela: &mut Window) {
    let grade = Grade::de(area);
    let area = grade.area(area);
    for linha in 0..grade.linhas {
        pintar_fileira(
            area,
            linha,
            grade.colunas,
            cor,
            |coluna| grade.acesa(coluna, linha, espera),
            janela,
        );
    }
}

impl RenderOnce for AreaDeSoltar {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let espera = janela.use_keyed_state(parte(&self.id, "espera"), cx, |_, _| Espera::Vazia);
        let atual = *espera.read(cx);
        let cor = match atual {
            Espera::Vazia => tema.borda.forte,
            Espera::ComArquivo => tema.texto_acento,
        };
        let trocar = move |nova: Espera, cx: &mut App| {
            espera.update(cx, |espera, cx| {
                if *espera != nova {
                    *espera = nova;
                    cx.notify();
                }
            });
        };
        let (ao_mover, ao_sair) = (trocar.clone(), trocar.clone());
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.nome)
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .size_full()
            .p(px(CELULAS_DE_RESPIRO * celula::MOVIMENTO))
            .child(
                canvas(
                    |_, _, _| (),
                    move |area, (), janela, _| pintar(area, atual, cor, janela),
                )
                .absolute()
                .inset_0(),
            )
            .children(self.conteudo)
            .when_some(self.ao_soltar, |area, acao| {
                area.on_drag_move(move |evento: &DragMoveEvent<ExternalPaths>, _, cx| {
                    let dentro = evento.bounds.contains(&evento.event.position);
                    ao_mover(
                        if dentro {
                            Espera::ComArquivo
                        } else {
                            Espera::Vazia
                        },
                        cx,
                    );
                })
                .on_file_drop_exit(move |_, _, cx| ao_sair(Espera::Vazia, cx))
                .on_drop(move |caminhos: &ExternalPaths, janela, cx| {
                    trocar(Espera::Vazia, cx);
                    acao(caminhos.paths(), janela, cx);
                })
            })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const GRADE: Grade = Grade {
        colunas: 41,
        linhas: 31,
    };

    fn acesas(espera: Espera) -> Vec<(usize, usize)> {
        (0..GRADE.linhas)
            .flat_map(|linha| (0..GRADE.colunas).map(move |coluna| (coluna, linha)))
            .filter(|(coluna, linha)| GRADE.acesa(*coluna, *linha, espera))
            .collect()
    }

    #[test]
    fn em_espera_a_volta_e_tracejada() {
        assert!(GRADE.acesa(20, 0, Espera::Vazia));
        assert!(!GRADE.acesa(21, 0, Espera::Vazia));
        assert!(!GRADE.acesa(20, 2, Espera::Vazia));
    }

    #[test]
    fn com_arquivo_a_volta_fecha_com_uma_celula() {
        let volta = acesas(Espera::ComArquivo);
        let tem_vizinha = |&(coluna, linha): &(usize, usize)| {
            volta
                .iter()
                .filter(|outra| outra.0.abs_diff(coluna).max(outra.1.abs_diff(linha)) == 1)
                .count()
                >= 2
        };
        assert!(volta.iter().all(tem_vizinha));
        assert!(!GRADE.acesa(20, 1, Espera::ComArquivo));
    }

    #[test]
    fn os_quatro_cantos_sao_iguais() {
        for espera in [Espera::Vazia, Espera::ComArquivo] {
            for (coluna, linha) in acesas(espera) {
                assert!(GRADE.acesa(GRADE.colunas - 1 - coluna, linha, espera));
                assert!(GRADE.acesa(coluna, GRADE.linhas - 1 - linha, espera));
            }
        }
        assert!(!GRADE.acesa(0, 0, Espera::ComArquivo));
    }

    #[test]
    fn grade_minuscula_nao_quebra() {
        let nada = Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(1.0), px(9.0)));
        assert_eq!(
            Grade::de(nada),
            Grade {
                colunas: 0,
                linhas: 1
            }
        );
    }
}
