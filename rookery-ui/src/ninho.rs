use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    App, Bounds, CursorStyle, DragMoveEvent, ElementId, Entity, ExternalPaths, InteractiveElement,
    IntoElement, Pixels, StatefulInteractiveElement, Styled, Window, canvas, point, px,
};
use rookery_tokens::{Cor, celula, curva, tempo};

use crate::mosaico::ItensArrastados;
use crate::movimento::compasso::{agora, na_batida, parado};
use crate::movimento::faixas::Celula;
use crate::movimento::frente::bayer;
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::pintar_celulas;

pub(crate) const FUNDURA: usize = 6;
const FECHA_DEPRESSA: f32 = 2.0;

#[derive(Default)]
pub(crate) struct Ninho {
    sobre: bool,
    em_cima: bool,
    marcha: Option<Marcha>,
}

impl Ninho {
    pub fn da(id: ElementId, janela: &mut Window, cx: &mut App) -> Entity<Self> {
        janela.use_keyed_state(id, cx, |_, _| Self::default())
    }

    fn mudar(&mut self, em_cima: bool, agora: Instant, parado: bool) {
        if em_cima != self.em_cima {
            self.em_cima = em_cima;
            self.marcha = match self.marcha {
                _ if parado => None,
                Some(mut marcha) => {
                    marcha.inverter(agora);
                    Some(marcha)
                }
                None if em_cima => Some(Marcha::nova(tempo::AVISO, agora)),
                None => {
                    let mut marcha = Marcha::no_fim(tempo::AVISO, agora);
                    marcha.inverter(agora);
                    Some(marcha)
                }
            };
        }
        self.marcha = self.marcha.filter(|marcha| !marcha.acabou(agora));
    }

    fn andado(&self, agora: Instant) -> f32 {
        match self.marcha {
            Some(marcha) => marcha.andado(curva::FREADA, agora),
            None if self.em_cima => 1.0,
            None => 0.0,
        }
    }
}

pub(crate) type Aceita = std::rc::Rc<dyn Fn(&[PathBuf]) -> bool>;

fn trocar(ninho: &Entity<Ninho>, em_cima: bool, cx: &mut App) {
    let (agora, parado) = (agora(cx), parado(cx));
    ninho.update(cx, |ninho, cx| {
        if ninho.sobre != em_cima {
            ninho.sobre = em_cima;
            ninho.mudar(em_cima, agora, parado);
            cx.notify();
        }
    });
}

pub(crate) fn sair(ninho: &Entity<Ninho>, cx: &mut App) {
    trocar(ninho, false, cx);
}

pub(crate) fn ouvir_arquivos<E: StatefulInteractiveElement>(
    peca: E,
    ninho: &Entity<Ninho>,
    aceita: Option<Aceita>,
) -> E {
    let (ao_mover, ao_sair) = (ninho.clone(), ninho.clone());
    peca.on_drag_move(move |evento: &DragMoveEvent<ExternalPaths>, janela, cx| {
        let dentro = evento.bounds.contains(&evento.event.position);
        let serve = aceita
            .as_ref()
            .is_none_or(|aceita| aceita(evento.drag(cx).paths()));
        if dentro && !serve {
            cx.set_active_drag_cursor_style(CursorStyle::OperationNotAllowed, janela);
        }
        trocar(&ao_mover, dentro && serve, cx);
    })
    .on_file_drop_exit(move |_, _, cx| sair(&ao_sair, cx))
}

pub(crate) fn ouvir_itens<E: InteractiveElement>(peca: E, ninho: &Entity<Ninho>) -> E {
    let ninho = ninho.clone();
    peca.on_drag_move(move |evento: &DragMoveEvent<ItensArrastados>, _, cx| {
        trocar(&ninho, evento.bounds.contains(&evento.event.position), cx);
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Borda {
    pub raio: f32,
    pub tracejada: Option<Cor>,
    pub fundura: usize,
    pub cor: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grade {
    colunas: usize,
    linhas: usize,
    raio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pinta {
    Nada,
    Espera,
    Arquivo,
}

impl Grade {
    fn de(area: Bounds<Pixels>, raio: f32) -> Self {
        let quantas = |tamanho: Pixels| {
            let cabem = (f32::from(tamanho) / celula::MOVIMENTO).floor() as usize;
            cabem - usize::from(cabem.is_multiple_of(2) && cabem > 0)
        };
        Self {
            colunas: quantas(area.size.width),
            linhas: quantas(area.size.height),
            raio: raio / celula::MOVIMENTO,
        }
    }

    fn area(self, dentro_de: Bounds<Pixels>) -> Bounds<Pixels> {
        let lado = |quantas: usize| px(celula::MOVIMENTO * quantas as f32);
        let sobra = |tamanho: Pixels, quantas| ((tamanho - lado(quantas)) / 2.0).floor();
        let origem = dentro_de.origin
            + point(
                sobra(dentro_de.size.width, self.colunas),
                sobra(dentro_de.size.height, self.linhas),
            );
        Bounds::new(origem, gpui::size(lado(self.colunas), lado(self.linhas)))
    }

    fn dentro_da_curva(self, coluna: f32, linha: f32) -> bool {
        self.ate_o_centro_da_curva(coluna, linha) <= self.raio
    }

    fn ate_o_centro_da_curva(self, coluna: f32, linha: f32) -> f32 {
        let falta = |posicao: f32, total: usize| {
            let centro = posicao + 0.5;
            (self.raio - centro)
                .max(centro - (total as f32 - self.raio))
                .max(0.0)
        };
        falta(coluna, self.colunas).hypot(falta(linha, self.linhas))
    }

    fn na_borda(self, coluna: f32, linha: f32) -> bool {
        let vizinhas = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
        self.dentro_da_curva(coluna, linha)
            && vizinhas
                .iter()
                .any(|(x, y)| !self.dentro_da_curva(coluna + x, linha + y))
    }

    fn fundura(self, celula: Celula) -> Option<usize> {
        let (coluna, linha) = (celula.coluna as f32, celula.linha as f32);
        if !self.dentro_da_curva(coluna, linha) {
            return None;
        }
        if self.na_borda(coluna, linha) {
            return Some(0);
        }
        let da_beira = |posicao: usize, total: usize| posicao.min(total - 1 - posicao);
        let reta = da_beira(celula.coluna, self.colunas).min(da_beira(celula.linha, self.linhas));
        let curva = (self.raio - self.ate_o_centro_da_curva(coluna, linha)).max(0.0) as usize;
        let no_canto = self.ate_o_centro_da_curva(coluna, linha) > 0.0;
        Some(if no_canto { reta.min(curva) } else { reta }.max(1))
    }

    fn pinta(self, celula: Celula, borda: &Borda, andado: f32) -> Pinta {
        let Some(fundura) = self.fundura(celula) else {
            return Pinta::Nada;
        };
        let ordem = bayer(celula.coluna, celula.linha);
        if fundura == 0 {
            let fechou = ordem < andado * FECHA_DEPRESSA;
            let no_tracejado = (celula.coluna + celula.linha).is_multiple_of(2);
            return match borda.tracejada {
                _ if fechou => Pinta::Arquivo,
                Some(_) if no_tracejado => Pinta::Espera,
                Some(_) | None => Pinta::Nada,
            };
        }
        let densidade = andado * (1.0 - fundura as f32 / (borda.fundura + 1) as f32);
        if fundura < borda.fundura && ordem < densidade {
            Pinta::Arquivo
        } else {
            Pinta::Nada
        }
    }
}

pub(crate) fn borda_do_ninho(
    ninho: &Entity<Ninho>,
    borda: Borda,
    aceso: bool,
) -> impl IntoElement + use<> {
    let ninho = ninho.clone();
    canvas(
        |_, _, _| (),
        move |area, (), janela, cx| {
            let (agora, parado) = (agora(cx), parado(cx));
            let arrastando = cx.has_active_drag();
            let (andado, proxima) = ninho.update(cx, |ninho, _| {
                ninho.sobre &= arrastando;
                ninho.mudar(ninho.sobre || aceso, agora, parado);
                let proxima = ninho.marcha.and_then(|marcha| marcha.proxima(agora));
                (ninho.andado(agora), proxima)
            });
            let borda = Borda {
                fundura: if parado { 1 } else { borda.fundura },
                ..borda
            };
            pintar(area, &borda, andado, janela);
            na_batida(proxima, janela, cx);
        },
    )
    .absolute()
    .inset(px(0.0))
}

fn pintar(area: Bounds<Pixels>, borda: &Borda, andado: f32, janela: &mut Window) {
    let grade = Grade::de(area, borda.raio);
    let area = grade.area(area);
    let mut com = |pinta: Pinta, cor: Cor| {
        pintar_celulas(
            area,
            0.0,
            cor,
            |celula| grade.pinta(celula, borda, andado) == pinta,
            janela,
        );
    };
    if let Some(cor) = borda.tracejada {
        com(Pinta::Espera, cor);
    }
    if andado > 0.0 {
        com(Pinta::Arquivo, borda.cor);
    }
}

#[cfg(test)]
mod testes {
    use rookery_tokens::{neutro, raio};

    use super::*;

    const GRADE: Grade = Grade {
        colunas: 41,
        linhas: 31,
        raio: raio::PAINEL / celula::MOVIMENTO,
    };

    const BORDA: Borda = Borda {
        raio: raio::PAINEL,
        tracejada: Some(neutro::N450),
        fundura: FUNDURA,
        cor: neutro::N900,
    };

    fn acesas(andado: f32, borda: &Borda) -> Vec<Celula> {
        (0..GRADE.linhas)
            .flat_map(|linha| (0..GRADE.colunas).map(move |coluna| Celula { coluna, linha }))
            .filter(|celula| GRADE.pinta(*celula, borda, andado) != Pinta::Nada)
            .collect()
    }

    #[test]
    fn em_espera_a_volta_e_tracejada() {
        let pinta = |coluna, linha| GRADE.pinta(Celula { coluna, linha }, &BORDA, 0.0);
        assert_eq!(pinta(20, 0), Pinta::Espera);
        assert_eq!(pinta(21, 0), Pinta::Nada);
        assert_eq!(pinta(20, 2), Pinta::Nada);
    }

    #[test]
    fn com_arquivo_a_borda_fecha_e_cresce_mais_densa_por_fora() {
        let em = |fundura| {
            let todas = acesas(1.0, &BORDA);
            let nela = |celula: &Celula| GRADE.fundura(*celula) == Some(fundura);
            let total = (0..GRADE.linhas)
                .flat_map(|linha| (0..GRADE.colunas).map(move |coluna| Celula { coluna, linha }))
                .filter(nela)
                .count();
            todas.iter().filter(|celula| nela(celula)).count() as f32 / total as f32
        };
        let densidades: Vec<f32> = (0..=FUNDURA).map(em).collect();
        assert_eq!(densidades[0], 1.0);
        assert_eq!(densidades[FUNDURA], 0.0);
        assert!(densidades[FUNDURA - 1] > 0.0, "{densidades:?}");
        assert!(densidades.is_sorted_by(|a, b| a >= b), "{densidades:?}");
    }

    #[test]
    fn com_movimento_reduzido_a_borda_cheia_tem_uma_celula() {
        let borda = Borda {
            fundura: 1,
            ..BORDA
        };
        let volta = acesas(1.0, &borda);
        let com_vizinha = |celula: &Celula| {
            volta
                .iter()
                .filter(|outra| {
                    let ao_lado = outra.coluna.abs_diff(celula.coluna);
                    ao_lado.max(outra.linha.abs_diff(celula.linha)) == 1
                })
                .count()
                >= 2
        };
        assert!(volta.iter().all(com_vizinha));
        assert!(volta.iter().all(|celula| GRADE.fundura(*celula) == Some(0)));
    }

    #[test]
    fn os_quatro_cantos_tem_a_mesma_fundura() {
        for linha in 0..GRADE.linhas {
            for coluna in 0..GRADE.colunas {
                let fundura = GRADE.fundura(Celula { coluna, linha });
                let do_outro_lado = Celula {
                    coluna: GRADE.colunas - 1 - coluna,
                    linha,
                };
                let embaixo = Celula {
                    coluna,
                    linha: GRADE.linhas - 1 - linha,
                };
                assert_eq!(fundura, GRADE.fundura(do_outro_lado));
                assert_eq!(fundura, GRADE.fundura(embaixo));
            }
        }
        let canto = Celula {
            coluna: 0,
            linha: 0,
        };
        assert_eq!(GRADE.fundura(canto), None);
    }

    #[test]
    fn grade_minuscula_nao_quebra() {
        let nada = Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(1.0), px(9.0)));
        let grade = Grade::de(nada, raio::PAINEL);
        assert_eq!((grade.colunas, grade.linhas), (0, 1));
    }

    #[test]
    fn sair_no_meio_volta_da_batida_em_que_estava() {
        let inicio = Instant::now();
        let mut ninho = Ninho::default();
        ninho.mudar(true, inicio, false);
        let meio = inicio + tempo::BATIDA * 5;
        let antes = ninho.andado(meio);
        ninho.mudar(false, meio, false);
        assert!(ninho.andado(meio) < antes);
        let fim = meio + tempo::AVISO;
        ninho.mudar(false, fim, false);
        assert_eq!((ninho.andado(fim), ninho.marcha), (0.0, None));
    }
}
