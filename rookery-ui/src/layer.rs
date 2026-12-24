use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Edges, Element, ElementId,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Point, Position, Size,
    Style, Window, point, px, size,
};
use rookery_tokens::espaco;

use crate::appearance::{Papel, papel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Camada {
    Recolhido = 1,
    Dialogo = 2,
    Menu = 3,
    Aviso = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Posicao {
    Abaixo,
    AbaixoComAMesmaLargura,
    AoLado,
    Ponto(Point<Pixels>),
    EmVolta(f32),
    NaBase { descida: f32 },
    JanelaInteira,
}

pub(crate) struct Suspenso {
    conteudo: Option<AnyElement>,
    posicao: Posicao,
    camada: Option<Camada>,
}

pub(crate) fn suspender(conteudo: impl IntoElement, posicao: Posicao, camada: Camada) -> Suspenso {
    Suspenso {
        conteudo: Some(conteudo.into_any_element()),
        posicao,
        camada: Some(camada),
    }
}

pub(crate) fn pousar(conteudo: impl IntoElement, posicao: Posicao) -> Suspenso {
    Suspenso {
        conteudo: Some(conteudo.into_any_element()),
        posicao,
        camada: None,
    }
}

impl Posicao {
    fn espaco(self, alvo: Bounds<Pixels>, tela: Size<Pixels>) -> Size<AvailableSpace> {
        match self {
            Self::JanelaInteira => tela.map(AvailableSpace::Definite),
            Self::EmVolta(folga) => alvo.dilate(px(folga)).size.map(AvailableSpace::Definite),
            Self::NaBase { .. } => size(
                AvailableSpace::Definite(alvo.size.width - px(2.0 * espaco::E16)),
                AvailableSpace::MaxContent,
            ),
            Self::AbaixoComAMesmaLargura => size(
                AvailableSpace::Definite(alvo.size.width),
                AvailableSpace::MaxContent,
            ),
            Self::Abaixo | Self::AoLado | Self::Ponto(_) => {
                size(AvailableSpace::MaxContent, AvailableSpace::MaxContent)
            }
        }
    }

    fn origem(
        self,
        alvo: Bounds<Pixels>,
        tamanho: Size<Pixels>,
        tela: Size<Pixels>,
    ) -> Point<Pixels> {
        let vao = px(espaco::E4);
        let origem = match self {
            Self::JanelaInteira => return Point::default(),
            Self::EmVolta(folga) => return alvo.dilate(px(folga)).origin,
            Self::NaBase { descida } => {
                return point(
                    (alvo.center().x - tamanho.width / 2.0).round(),
                    alvo.bottom() - px(espaco::E16) - tamanho.height + px(descida),
                );
            }
            Self::Abaixo | Self::AbaixoComAMesmaLargura => point(
                alvo.left(),
                do_lado_que_cabe(
                    alvo.bottom() + vao,
                    alvo.top() - vao - tamanho.height,
                    tamanho.height,
                    tela.height,
                ),
            ),
            Self::AoLado => point(
                do_lado_que_cabe(
                    alvo.right() + vao,
                    alvo.left() - vao - tamanho.width,
                    tamanho.width,
                    tela.width,
                ),
                alvo.top() - vao,
            ),
            Self::Ponto(ponto) => ponto,
        };
        point(
            dentro(origem.x, tamanho.width, tela.width),
            dentro(origem.y, tamanho.height, tela.height),
        )
    }

    fn mascara(self, alvo: Bounds<Pixels>) -> Option<ContentMask<Pixels>> {
        match self {
            Self::NaBase { descida } if descida != 0.0 => Some(ContentMask { bounds: alvo }),
            _ => None,
        }
    }
}

fn do_lado_que_cabe(primeiro: Pixels, oposto: Pixels, tamanho: Pixels, limite: Pixels) -> Pixels {
    let margem = px(espaco::E8);
    if primeiro + tamanho > limite - margem && oposto >= margem {
        oposto
    } else {
        primeiro
    }
}

fn dentro(inicio: Pixels, tamanho: Pixels, limite: Pixels) -> Pixels {
    let margem = px(espaco::E8);
    inicio.min(limite - margem - tamanho).max(margem).round()
}

impl Element for Suspenso {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        janela: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let estilo = Style {
            position: Position::Absolute,
            inset: Edges::all(px(0.0).into()),
            ..Style::default()
        };
        (janela.request_layout(estilo, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        alvo: Bounds<Pixels>,
        _pedido: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        let Some(mut conteudo) = self
            .conteudo
            .take()
            .filter(|_| papel(cx) != Some(Papel::Fantasma))
        else {
            return;
        };
        let tela = janela.viewport_size();
        let tamanho = conteudo.layout_as_root(self.posicao.espaco(alvo, tela), janela, cx);
        let origem = self.posicao.origem(alvo, tamanho, tela);
        let Some(camada) = self.camada else {
            conteudo.prepaint_at(origem, janela, cx);
            self.conteudo = Some(conteudo);
            return;
        };
        let mascara = self.posicao.mascara(alvo);
        janela.defer_draw(conteudo, origem, camada as usize, mascara);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        _alvo: Bounds<Pixels>,
        _pedido: &mut (),
        _preparo: &mut (),
        janela: &mut Window,
        cx: &mut App,
    ) {
        if let Some(conteudo) = &mut self.conteudo {
            conteudo.paint(janela, cx);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const TELA: Size<Pixels> = Size {
        width: px(400.0),
        height: px(300.0),
    };

    fn botao(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(28.0), px(28.0)))
    }

    fn menu() -> Size<Pixels> {
        size(px(180.0), px(100.0))
    }

    #[test]
    fn abre_quatro_abaixo_do_botao() {
        let origem = Posicao::Abaixo.origem(botao(20.0, 20.0), menu(), TELA);
        assert_eq!(origem, point(px(20.0), px(52.0)));
    }

    #[test]
    fn vira_para_cima_quando_nao_cabe_embaixo() {
        let origem = Posicao::Abaixo.origem(botao(20.0, 250.0), menu(), TELA);
        assert_eq!(origem, point(px(20.0), px(146.0)));
    }

    #[test]
    fn submenu_vira_para_a_esquerda_na_borda() {
        let origem = Posicao::AoLado.origem(botao(360.0, 20.0), menu(), TELA);
        assert_eq!(origem.x, px(176.0));
    }

    #[test]
    fn na_base_fica_no_meio_a_dezesseis_da_borda() {
        let painel = Bounds::new(point(px(100.0), px(0.0)), size(px(300.0), px(200.0)));
        let em = |descida| Posicao::NaBase { descida }.origem(painel, menu(), TELA);
        assert_eq!(em(0.0), point(px(160.0), px(84.0)));
        assert_eq!(em(60.0), point(px(160.0), px(144.0)));
        assert!(Posicao::NaBase { descida: 0.0 }.mascara(painel).is_none());
        assert!(Posicao::NaBase { descida: 9.0 }.mascara(painel).is_some());
    }

    #[test]
    fn nunca_sai_da_janela() {
        let ponto = Posicao::Ponto(point(px(390.0), px(290.0)));
        let origem = ponto.origem(botao(0.0, 0.0), menu(), TELA);
        assert_eq!(origem, point(px(212.0), px(192.0)));
    }
}
