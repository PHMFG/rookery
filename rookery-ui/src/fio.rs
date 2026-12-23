use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, Point, RenderOnce, Styled, Window, canvas, point,
    px, size,
};
use rookery_tokens::{Cor, celula, curva, tempo};

use crate::aparencia::ComTema;
use crate::movimento::compasso::{agora, na_batida, nascimento};
use crate::movimento::curva::andado;
use crate::movimento::faixas::Celula;
use crate::movimento::marcha::Marcha;
use crate::movimento::pintura::pintar_celulas;
use crate::peca::parte;

type AoEncostar = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Fio {
    id: ElementId,
    saida: Point<Pixels>,
    chegada: Point<Pixels>,
    cor: Option<Cor>,
    ao_encostar: Option<AoEncostar>,
}

impl Fio {
    pub fn novo(id: impl Into<ElementId>, saida: Point<Pixels>, chegada: Point<Pixels>) -> Self {
        Self {
            id: id.into(),
            saida,
            chegada,
            cor: None,
            ao_encostar: None,
        }
    }

    pub fn cor(mut self, cor: Cor) -> Self {
        self.cor = Some(cor);
        self
    }

    pub fn ao_encostar(mut self, acao: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.ao_encostar = Some(Rc::new(acao));
        self
    }
}

fn em_celulas(ponto: Point<Pixels>) -> (i32, i32) {
    let para = |tamanho: Pixels| (f32::from(tamanho) / celula::MOVIMENTO).floor() as i32;
    (para(ponto.x), para(ponto.y))
}

fn caminho(saida: (i32, i32), chegada: (i32, i32)) -> Vec<(i32, i32)> {
    let passos = (chegada.0 - saida.0).abs().max(1);
    let sentido = (chegada.0 - saida.0).signum();
    let descida = (chegada.1 - saida.1) as f32;
    let mut celulas = Vec::new();
    let mut antes = saida.1;
    for passo in 0..=passos {
        let parte = andado(curva::S, passo as f32 / passos as f32);
        let linha = saida.1 + (descida * parte).round() as i32;
        let coluna = saida.0 + sentido * passo;
        let mut atual = antes;
        while atual != linha {
            celulas.push((coluna, atual));
            atual += (linha - antes).signum();
        }
        celulas.push((coluna, linha));
        antes = linha;
    }
    celulas.dedup();
    celulas
}

fn pintar(origem: Point<Pixels>, celulas: &[(i32, i32)], cor: Cor, janela: &mut Window) {
    let (Some(esquerda), Some(topo)) = (
        celulas.iter().map(|celula| celula.0).min(),
        celulas.iter().map(|celula| celula.1).min(),
    ) else {
        return;
    };
    let maior = |lado: fn(&(i32, i32)) -> i32| celulas.iter().map(lado).max().unwrap_or_default();
    let quantas = |maior: i32, menor: i32| (maior - menor + 1) as usize;
    let grade = (
        quantas(maior(|celula| celula.0), esquerda),
        quantas(maior(|celula| celula.1), topo),
    );
    let mut acesas = vec![false; grade.0 * grade.1];
    for (coluna, linha) in celulas {
        acesas[(linha - topo) as usize * grade.0 + (coluna - esquerda) as usize] = true;
    }
    let lado = |quantas: f32| px(celula::MOVIMENTO * quantas);
    let area = Bounds::new(
        origem + point(lado(esquerda as f32), lado(topo as f32)),
        size(lado(grade.0 as f32), lado(grade.1 as f32)),
    );
    let acesa = |celula: Celula| acesas[celula.linha * grade.0 + celula.coluna];
    pintar_celulas(area, 0.0, cor, acesa, janela);
}

impl RenderOnce for Fio {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cor = self.cor.unwrap_or(cx.tema().texto_acento);
        let avisado = janela.use_keyed_state(parte(&self.id, "avisado"), cx, |_, _| false);
        let nasceu = nascimento(self.id, janela, cx);
        let marcha = nasceu.map(|nasceu| Marcha::nova(tempo::CONTEUDO, nasceu));
        let celulas = caminho(em_celulas(self.saida), em_celulas(self.chegada));
        let ao_encostar = self.ao_encostar;
        canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let agora = agora(cx);
                let andado = marcha.map_or(1.0, |marcha| marcha.andado(curva::S, agora));
                let prontas = (andado * celulas.len() as f32).round() as usize;
                pintar(area.origin, &celulas[..prontas], cor, janela);
                na_batida(marcha.and_then(|marcha| marcha.proxima(agora)), janela, cx);
                if andado >= 1.0 && !*avisado.read(cx) {
                    avisado.update(cx, |avisado, _| *avisado = true);
                    if let Some(acao) = ao_encostar {
                        janela.defer(cx, move |janela, cx| acao(janela, cx));
                    }
                }
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_caminho_sai_reto_cruza_e_entra_reto() {
        let celulas = caminho((0, 0), (30, 12));
        assert_eq!(celulas.first(), Some(&(0, 0)));
        assert_eq!(celulas.last(), Some(&(30, 12)));
        assert!(celulas.contains(&(3, 0)) && celulas.contains(&(28, 12)));
    }

    #[test]
    fn o_caminho_nao_tem_buraco() {
        for chegada in [(30, 12), (-20, 7), (4, -30), (0, 9), (5, 0)] {
            let celulas = caminho((0, 0), chegada);
            for par in celulas.windows(2) {
                let passo = (par[1].0 - par[0].0).abs().max((par[1].1 - par[0].1).abs());
                assert_eq!(passo, 1, "{chegada:?}: {par:?}");
            }
        }
    }
}
