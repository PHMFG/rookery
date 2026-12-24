use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ContentMask, Div, InteractiveElement, ParentElement, Pixels, Point, Styled,
    Window, canvas, div, point, px,
};
use rookery_tokens::{Cor, curva, espaco, frente, raio, tempo, traco};

use crate::aparencia::{ComTema, tinta};
use crate::medida;
use crate::movimento::compasso::{agora, na_batida, no_proximo_quadro, parado};
use crate::movimento::frente::Avanco;
use crate::movimento::marcha::{Deslize, Marcha};
use crate::movimento::pintura::{
    Traco, em_celulas, grade_de, pintar_celulas, pintar_traco, recortar,
};

const FUNDO_QUASE_PRONTO: Duration = Duration::from_millis(100);
const ENTRE_LINHAS: Duration = Duration::from_millis(67);
const LINHAS_EM_FILA: usize = 5;
const ALCANCE_DA_SOMBRA: f32 = 64.0;

fn texto_ao_sumir() -> Duration {
    tempo::TEXTO / 2
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Comeco {
    desde: Instant,
    ancora: Option<Point<Pixels>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Saida {
    tempo_aberto: f32,
    texto: Marcha,
    celulas: Marcha,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Desdobra {
    comeco: Option<Comeco>,
    saida: Option<Saida>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Folha {
    pub raio: f32,
    pub fundo: Cor,
    pub borda: Option<Cor>,
}

impl Folha {
    pub fn flutuante(raio: f32, cx: &App) -> Self {
        let tema = cx.tema();
        Self {
            raio,
            fundo: tema.fundo.flutuante,
            borda: Some(tema.borda.sutil),
        }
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
            comeco: (!parado(cx)).then(|| Comeco {
                desde: agora(cx),
                ancora,
            }),
            saida: None,
        }
    }

    pub fn recolher(self, cx: &mut App) -> Option<Self> {
        if parado(cx) {
            return None;
        }
        self.recolhendo(agora(cx))
    }

    fn recolhendo(self, agora: Instant) -> Option<Self> {
        let comeco = self.comeco?;
        let tempo_aberto = Marcha::nova(tempo::TROCA, comeco.desde).tempo(agora);
        let texto = texto_ao_sumir();
        Some(Self {
            comeco: Some(comeco),
            saida: Some(Saida {
                tempo_aberto,
                texto: Marcha::voltando(texto, agora),
                celulas: Marcha::voltando(tempo::TEXTO - texto, agora + texto),
            }),
        })
    }

    pub fn chegada_da_linha(&self, indice: usize, agora: Instant) -> f32 {
        if let Some(saida) = self.saida {
            return saida.texto.tempo(agora);
        }
        let Some(comeco) = self.comeco else {
            return 1.0;
        };
        let vez = indice.min(LINHAS_EM_FILA) as u32;
        let desde = comeco.desde + FUNDO_QUASE_PRONTO + ENTRE_LINHAS * vez;
        Deslize::novo(tempo::TEXTO, desde).andado(curva::FREADA, agora)
    }

    pub fn acompanhar(&self, linhas: usize, janela: &Window, cx: &App) {
        if self.chegada_da_linha(linhas.saturating_sub(1), agora(cx)) < 1.0 {
            no_proximo_quadro(janela);
        }
    }

    fn marcha(&self) -> Option<Marcha> {
        self.comeco
            .map(|comeco| Marcha::nova(tempo::TROCA, comeco.desde))
    }

    pub fn acabou(&self, agora: Instant) -> bool {
        match self.saida {
            Some(saida) => saida.celulas.acabou(agora),
            None => self.marcha().is_none_or(|marcha| marcha.acabou(agora)),
        }
    }

    fn andado_em(&self, agora: Instant) -> f32 {
        match self.saida {
            Some(saida) => crate::movimento::curva::andado(
                curva::FREADA,
                saida.tempo_aberto * saida.celulas.tempo(agora),
            ),
            None => self
                .marcha()
                .map_or(1.0, |marcha| marcha.andado(curva::FREADA, agora)),
        }
    }

    fn proxima(&self, agora: Instant) -> Option<Instant> {
        match self.saida {
            Some(saida) => [saida.texto.proxima(agora), saida.celulas.proxima(agora)]
                .into_iter()
                .flatten()
                .min(),
            None => self.marcha()?.proxima(agora),
        }
    }

    pub fn abrir(self, folha: Folha, cx: &App) -> Div {
        let moldura = div().relative().rounded(px(folha.raio));
        let com_borda = |peca: Div, cor| match folha.borda {
            Some(_) => peca.border(px(traco::FINO)).border_color(cor),
            None => peca,
        };
        let borda = folha.borda.map_or(tinta(folha.fundo), tinta);
        if self.acabou(agora(cx)) {
            let pronta = com_borda(moldura, borda).bg(tinta(folha.fundo));
            return match folha.borda {
                Some(_) => pronta.shadow(medida::flutua()),
                None => pronta,
            };
        }
        let fora = match folha.borda {
            Some(_) => -traco::FINO,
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
        let Some(comeco) = self.comeco else {
            return;
        };
        let andado = self.andado_em(agora);
        let ancora = comeco.ancora.unwrap_or(area.origin);
        let ponto = em_celulas(area, dentro(area, ancora));
        let grade = grade_de(area);
        let passou = Avanco::do_ponto(ponto, frente::MEDIA, andado).na(grade);
        if folha.borda.is_some() {
            pintar_sombra(area, folha.raio, andado, janela);
        }
        pintar_celulas(area, folha.raio, folha.fundo, passou, janela);
        if let Some(cor) = folha.borda {
            let traco = Traco {
                raio: folha.raio,
                espessura: traco::FINO,
                cor,
            };
            recortar(area, passou, janela, |janela| {
                pintar_traco(area, &traco, janela);
            });
        }
        na_batida(self.proxima(agora), janela, cx);
    }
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

fn pintar_sombra(area: Bounds<Pixels>, raio: f32, andado: f32, janela: &mut Window) {
    let mut sombras = medida::flutua();
    for sombra in &mut sombras {
        sombra.color.a *= andado * andado;
    }
    for bounds in em_volta(area) {
        janela.with_content_mask(Some(ContentMask { bounds }), |janela| {
            janela.paint_drop_shadows(area, px(raio).into(), &sombras);
        });
    }
}

pub(crate) fn painel(desdobra: Desdobra, cx: &App) -> Div {
    desdobra
        .abrir(Folha::flutuante(raio::FLUTUANTE, cx), cx)
        .flex()
        .flex_col()
        .p(px(espaco::E4))
}

pub(crate) fn superficie(desdobra: Desdobra, cx: &App) -> Div {
    painel(desdobra, cx).occlude()
}

#[cfg(test)]
mod testes {
    use gpui::size;

    use super::*;

    fn aberta(desde: Instant) -> Desdobra {
        Desdobra {
            comeco: Some(Comeco {
                desde,
                ancora: None,
            }),
            saida: None,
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
        assert!(aberta(agora).acabou(agora + tempo::TROCA));
    }

    #[test]
    fn o_botao_que_chamou_fica_fora_mas_a_frente_nasce_na_borda() {
        let area = Bounds::new(point(px(20.0), px(52.0)), size(px(180.0), px(100.0)));
        assert_eq!(
            dentro(area, point(px(34.0), px(34.0))),
            point(px(34.0), px(52.0))
        );
    }

    #[test]
    fn fechar_no_meio_da_abertura_parte_do_mesmo_andado() {
        let inicio = Instant::now();
        let meio = inicio + tempo::TROCA / 2;
        let antes = aberta(inicio);
        let fechada = antes.recolhendo(meio).expect("com movimento há saída");
        assert_eq!(fechada.andado_em(meio), antes.andado_em(meio));
    }

    #[test]
    fn enquanto_o_texto_some_as_celulas_ficam_cheias() {
        let inicio = Instant::now();
        let fechar = inicio + tempo::TROCA;
        let fechada = aberta(inicio).recolhendo(fechar).expect("com movimento");
        let cheia = fechada.andado_em(fechar);
        for ms in (0..=200).step_by(10) {
            let agora = fechar + Duration::from_millis(ms);
            if fechada.chegada_da_linha(0, agora) > 0.0 {
                assert_eq!(fechada.andado_em(agora), cheia, "{ms} ms");
            }
        }
        assert_eq!(fechada.chegada_da_linha(0, fechar + texto_ao_sumir()), 0.0);
    }

    #[test]
    fn a_saida_se_desfaz_em_cerca_de_duzentos_ms() {
        let inicio = Instant::now();
        let fechar = inicio + tempo::TROCA;
        let fechada = aberta(inicio).recolhendo(fechar).expect("com movimento");
        assert!(!fechada.acabou(fechar + tempo::TEXTO - Duration::from_millis(50)));
        assert!(fechada.acabou(fechar + tempo::TEXTO));
        assert!(fechada.andado_em(fechar + tempo::TEXTO) < f32::EPSILON);
    }

    #[test]
    fn sem_abertura_nao_ha_saida() {
        let agora = Instant::now();
        assert!(Desdobra::pronta().recolhendo(agora).is_none());
    }
}
