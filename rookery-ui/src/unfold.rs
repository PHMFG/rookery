use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, BoxShadow, ContentMask, Div, InteractiveElement, ParentElement, Pixels, Point,
    Styled, Window, canvas, div, point, px,
};
use rookery_tokens::{Color, cell, curve, duration, front, radius, space, stroke};

use crate::appearance::{ComTema, tinta};
use crate::motion::bands::Celula;
use crate::motion::clip::Recorte;
use crate::motion::clock::{agora, na_batida, no_proximo_quadro, parado};
use crate::motion::front::{Avanco, Origem, bayer};
use crate::motion::painting::{
    Traco, em_celulas, grade_de, pintar_celulas, pintar_liso, pintar_traco, recortar, so_as_celulas,
};
use crate::motion::playback::{Deslize, Marcha};
use crate::size;

const FUNDO_QUASE_PRONTO: Duration = Duration::from_millis(100);
const ENTRE_LINHAS: Duration = Duration::from_millis(67);
const LINHAS_EM_FILA: usize = 5;
const CELULAS_DA_SOMBRA: usize = 16;
const ALCANCE_DA_SOMBRA: f32 = CELULAS_DA_SOMBRA as f32 * cell::MOTION;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Desdobra {
    ancora: Option<Point<Pixels>>,
    desde: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Desmanche {
    pub area: Bounds<Pixels>,
    ponto: Point<Pixels>,
    aberta: f32,
    alcance: f32,
    sombra: f32,
    marcha: Marcha,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Folha {
    pub raio: f32,
    pub fundo: Color,
    pub borda: Option<Color>,
}

impl Folha {
    pub fn flutuante(raio: f32, cx: &App) -> Self {
        let tema = cx.tema();
        Self {
            raio,
            fundo: tema.background.floating,
            borda: Some(tema.border.subtle),
        }
    }

    fn traco(&self) -> Option<Traco> {
        self.borda.map(|cor| Traco {
            raio: self.raio,
            espessura: stroke::THIN,
            cor,
        })
    }
}

impl Desdobra {
    pub fn pronta() -> Self {
        Self::default()
    }

    pub fn da_mao(janela: &Window, cx: &mut App) -> Self {
        let ancora = (!janela.last_input_was_keyboard()).then(|| janela.mouse_position());
        Self::de(ancora, cx)
    }

    pub fn de(ancora: Option<Point<Pixels>>, cx: &mut App) -> Self {
        Self {
            ancora,
            desde: (!parado(cx)).then(|| agora(cx)),
        }
    }

    pub fn chegada_da_linha(&self, indice: usize, agora: Instant) -> f32 {
        let Some(desde) = self.desde else {
            return 1.0;
        };
        let vez = indice.min(LINHAS_EM_FILA) as u32;
        let desde = desde + FUNDO_QUASE_PRONTO + ENTRE_LINHAS * vez;
        Deslize::novo(duration::TEXT, desde).andado(curve::EASE_OUT, agora)
    }

    pub fn acompanhar(&self, linhas: usize, janela: &Window, cx: &App) {
        if self.chegada_da_linha(linhas.saturating_sub(1), agora(cx)) < 1.0 {
            no_proximo_quadro(janela);
        }
    }

    fn marcha(&self) -> Option<Marcha> {
        self.desde.map(|desde| Marcha::nova(duration::SWAP, desde))
    }

    fn andado(&self, agora: Instant) -> f32 {
        self.marcha()
            .map_or(1.0, |marcha| marcha.andado(curve::EASE_OUT, agora))
    }

    fn ponto_em(&self, area: Bounds<Pixels>) -> Point<Pixels> {
        dentro(area, self.ancora.unwrap_or(area.origin))
    }

    pub fn desmanchar(&self, area: Bounds<Pixels>, cx: &mut App) -> Option<Desmanche> {
        (!parado(cx)).then(|| self.desmanche(area, agora(cx)))
    }

    fn desmanche(&self, area: Bounds<Pixels>, agora: Instant) -> Desmanche {
        let ponto = self.ponto_em(area);
        let andado = self.andado(agora);
        let aberta = andado * caminho_ate_o_fim(area, ponto);
        Desmanche {
            area,
            ponto,
            aberta,
            alcance: aberta,
            sombra: andado * andado,
            marcha: Marcha::nova(duration::RESPONSE, agora),
        }
    }

    fn acabou(&self, agora: Instant) -> bool {
        self.marcha().is_none_or(|marcha| marcha.acabou(agora))
    }

    pub fn abrir(self, folha: Folha, cx: &App) -> Div {
        let moldura = div().relative().rounded(px(folha.raio));
        let com_borda = |peca: Div, cor| match folha.borda {
            Some(_) => peca.border(px(stroke::THIN)).border_color(cor),
            None => peca,
        };
        let borda = folha.borda.map_or(tinta(folha.fundo), tinta);
        if self.acabou(agora(cx)) {
            let pronta = com_borda(moldura, borda).bg(tinta(folha.fundo));
            return match folha.borda {
                Some(_) => pronta.shadow(size::flutua()),
                None => pronta,
            };
        }
        let fora = match folha.borda {
            Some(_) => -stroke::THIN,
            None => 0.0,
        };
        com_borda(moldura, gpui::transparent_black()).child(
            canvas(
                |_, _, _| (),
                move |area, (), janela, cx| self.pintar(area, folha, janela, cx),
            )
            .absolute()
            .inset(px(fora)),
        )
    }

    fn pintar(self, area: Bounds<Pixels>, folha: Folha, janela: &mut Window, cx: &App) {
        let agora = agora(cx);
        let Some(marcha) = self.marcha() else {
            return;
        };
        let andado = self.andado(agora);
        let ponto = em_celulas(area, self.ponto_em(area));
        let passou = Avanco::do_ponto(ponto, front::MEDIUM, andado).na(grade_de(area));
        if folha.borda.is_some() {
            pintar_sombra(area, folha.raio, andado * andado, janela);
        }
        pintar_celulas(area, folha.raio, folha.fundo, passou, janela);
        if let Some(traco) = folha.traco() {
            recortar(area, passou, janela, |janela| {
                pintar_traco(area, &traco, janela);
            });
        }
        na_batida(marcha.proxima(agora), janela, cx);
    }
}

impl Desmanche {
    pub fn com_outra(self, area: Bounds<Pixels>) -> (Self, Self) {
        let aberta = caminho_ate_o_fim(area, self.ponto);
        let alcance = self.alcance.max(aberta);
        (
            Self { alcance, ..self },
            Self {
                area,
                aberta,
                alcance,
                ..self
            },
        )
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        self.marcha.acabou(agora)
    }

    fn resta(&self, agora: Instant, em_volta: usize) -> impl Fn(Celula) -> bool + use<> {
        let grade = grade_de(self.area);
        let (coluna, linha) = em_celulas(self.area, self.ponto);
        let origem = Origem::Ponto { coluna, linha };
        let falta = 1.0 - self.marcha.andado(curve::EASE_OUT, agora);
        let limite = self.aberta.min(self.alcance * falta);
        let na_folha = move |celula: usize, total: usize| {
            celula.saturating_sub(em_volta).min(total.saturating_sub(1))
        };
        move |celula| {
            let mais_perto = Celula {
                coluna: na_folha(celula.coluna, grade.0),
                linha: na_folha(celula.linha, grade.1),
            };
            let ordem = origem.distancia(mais_perto, grade)
                + front::MEDIUM * bayer(celula.coluna, celula.linha);
            ordem < limite
        }
    }

    fn pintar_sombra(&self, raio: f32, agora: Instant, janela: &mut Window) {
        let sombras = sombras_com(self.sombra);
        recortar(
            self.area.dilate(px(ALCANCE_DA_SOMBRA)),
            self.resta(agora, CELULAS_DA_SOMBRA),
            janela,
            |janela| janela.paint_drop_shadows(self.area, px(raio).into(), &sombras),
        );
    }

    pub fn recorte(&self, agora: Instant) -> Recorte {
        so_as_celulas(self.area, self.resta(agora, 0))
    }

    pub fn fechar(self, folha: Folha, recorte: &Recorte, cx: &App) -> Div {
        let recorte = recorte.clone();
        let agora = agora(cx);
        let pintura = canvas(
            |_, _, _| (),
            move |_, (), janela, cx| {
                let area = self.area;
                if folha.borda.is_some() {
                    self.pintar_sombra(folha.raio, agora, janela);
                }
                recorte.pintar(area, janela, |janela| {
                    pintar_liso(area, folha.raio, folha.fundo, janela);
                    if let Some(traco) = folha.traco() {
                        pintar_traco(area, &traco, janela);
                    }
                });
                na_batida(self.marcha.proxima(agora), janela, cx);
            },
        );
        let borda = folha.borda.map_or(0.0, |_| stroke::THIN);
        div()
            .relative()
            .w(self.area.size.width)
            .h(self.area.size.height)
            .border(px(borda))
            .border_color(gpui::transparent_black())
            .child(pintura.absolute().inset(px(-borda)))
    }
}

fn caminho_ate_o_fim(area: Bounds<Pixels>, ponto: Point<Pixels>) -> f32 {
    let (coluna, linha) = em_celulas(area, ponto);
    Origem::Ponto { coluna, linha }.maior(grade_de(area)) + front::MEDIUM
}

fn dentro(area: Bounds<Pixels>, ponto: Point<Pixels>) -> Point<Pixels> {
    point(
        ponto.x.max(area.left()).min(area.right()),
        ponto.y.max(area.top()).min(area.bottom()),
    )
}

fn em_volta(area: Bounds<Pixels>) -> [Bounds<Pixels>; 4] {
    let fora = area.dilate(px(ALCANCE_DA_SOMBRA));
    [
        Bounds::from_corners(fora.origin, point(fora.right(), area.top())),
        Bounds::from_corners(point(fora.left(), area.bottom()), fora.bottom_right()),
        Bounds::from_corners(point(fora.left(), area.top()), area.bottom_left()),
        Bounds::from_corners(area.top_right(), point(fora.right(), area.bottom())),
    ]
}

fn sombras_com(forca: f32) -> Vec<BoxShadow> {
    let mut sombras = size::flutua();
    for sombra in &mut sombras {
        sombra.color.a *= forca;
    }
    sombras
}

fn pintar_sombra(area: Bounds<Pixels>, raio: f32, forca: f32, janela: &mut Window) {
    let sombras = sombras_com(forca);
    for bounds in em_volta(area) {
        janela.with_content_mask(Some(ContentMask { bounds }), |janela| {
            janela.paint_drop_shadows(area, px(raio).into(), &sombras);
        });
    }
}

pub(crate) fn superficie(desdobra: Desdobra, cx: &App) -> Div {
    desdobra
        .abrir(Folha::flutuante(radius::FLOATING, cx), cx)
        .occlude()
        .flex()
        .flex_col()
        .p(px(space::S4))
}

#[cfg(test)]
mod testes {
    use gpui::size;

    use super::*;

    fn aberta(desde: Instant) -> Desdobra {
        Desdobra {
            ancora: None,
            desde: Some(desde),
        }
    }

    #[test]
    fn a_segunda_linha_vem_depois_da_primeira() {
        let inicio = Instant::now();
        let desdobra = aberta(inicio);
        let em = |indice, ms| desdobra.chegada_da_linha(indice, inicio + Duration::from_millis(ms));
        assert_eq!(em(0, 100), 0.0);
        assert!(em(0, 160) > em(1, 160) && em(1, 160) == 0.0);
        assert_eq!((em(0, 300), em(1, 367)), (1.0, 1.0));
        assert_eq!(em(5, 500), em(40, 500));
    }

    #[test]
    fn pronta_nao_espera_nada() {
        let agora = Instant::now();
        assert_eq!(Desdobra::pronta().chegada_da_linha(3, agora), 1.0);
        assert!(Desdobra::pronta().acabou(agora));
        assert!(!aberta(agora).acabou(agora));
        assert!(aberta(agora).acabou(agora + duration::SWAP));
    }

    #[test]
    fn o_botao_que_chamou_fica_fora_mas_a_frente_nasce_na_borda() {
        let area = Bounds::new(point(px(20.0), px(52.0)), size(px(180.0), px(100.0)));
        assert_eq!(
            dentro(area, point(px(34.0), px(34.0))),
            point(px(34.0), px(52.0))
        );
    }

    fn folha(x: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(50.0)), size(px(180.0), px(130.0)))
    }

    fn restam(desmanche: &Desmanche, agora: Instant) -> Vec<(usize, usize)> {
        let (colunas, linhas) = grade_de(desmanche.area);
        let resta = desmanche.resta(agora, 0);
        (0..linhas)
            .flat_map(|linha| (0..colunas).map(move |coluna| (coluna, linha)))
            .filter(|(coluna, linha)| {
                resta(Celula {
                    coluna: *coluna,
                    linha: *linha,
                })
            })
            .collect()
    }

    #[test]
    fn a_saida_comeca_no_primeiro_quadro_e_recua_ate_o_ponto() {
        let inicio = Instant::now();
        let ancora = point(px(110.0), px(100.0));
        let desdobra = Desdobra {
            ancora: Some(ancora),
            desde: None,
        };
        let desmanche = desdobra.desmanche(folha(20.0), inicio);
        let quadros: Vec<_> = (0..10)
            .map(|batida| restam(&desmanche, inicio + duration::BEAT * batida))
            .collect();
        let inteira = 45 * 33;
        assert!((inteira / 3..inteira * 9 / 10).contains(&quadros[0].len()));
        for par in quadros.windows(2) {
            assert!(par[1].iter().all(|celula| par[0].contains(celula)));
        }
        assert!(quadros[4].iter().all(|(coluna, linha)| {
            coluna.abs_diff(22) <= front::MEDIUM as usize
                && linha.abs_diff(12) <= front::MEDIUM as usize
        }));
        assert!(!quadros[4].is_empty() && quadros[9].is_empty());
        assert!(desmanche.acabou(inicio + duration::RESPONSE));
    }

    #[test]
    fn fechar_no_meio_da_abertura_nao_mostra_o_que_ainda_nao_tinha_aberto() {
        let inicio = Instant::now();
        let desdobra = aberta(inicio);
        let area = folha(20.0);
        let agora = inicio + duration::BEAT;
        let ponto = em_celulas(area, area.origin);
        let andado = desdobra.andado(agora);
        let ja_aberta = Avanco::do_ponto(ponto, front::MEDIUM, andado).na(grade_de(area));
        let restam = restam(&desdobra.desmanche(area, agora), agora);
        assert!(!restam.is_empty());
        assert!(restam.iter().all(|(coluna, linha)| ja_aberta(Celula {
            coluna: *coluna,
            linha: *linha
        })));
    }

    #[test]
    fn o_submenu_mais_longe_do_ponto_some_antes() {
        let inicio = Instant::now();
        let (perto, longe) = Desdobra::pronta()
            .desmanche(folha(20.0), inicio)
            .com_outra(folha(204.0));
        let em = |desmanche: &Desmanche, batida| {
            restam(desmanche, inicio + duration::BEAT * batida).len()
        };
        assert!(em(&perto, 0) > em(&longe, 0) && em(&longe, 0) > 0);
        assert!(em(&perto, 2) > 0 && em(&longe, 2) == 0);
        assert_eq!((em(&perto, 9), em(&longe, 9)), (0, 0));
    }
}
