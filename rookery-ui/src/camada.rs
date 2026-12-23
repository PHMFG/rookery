use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Edges, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Point, Position, Size, Style, Window, point,
    px, size,
};
use rookery_tokens::espaco;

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
    JanelaInteira,
}

pub(crate) struct Suspenso {
    conteudo: Option<AnyElement>,
    posicao: Posicao,
    camada: Camada,
}

pub(crate) fn suspender(conteudo: impl IntoElement, posicao: Posicao, camada: Camada) -> Suspenso {
    Suspenso {
        conteudo: Some(conteudo.into_any_element()),
        posicao,
        camada,
    }
}

impl Posicao {
    fn espaco(self, alvo: Bounds<Pixels>, tela: Size<Pixels>) -> Size<AvailableSpace> {
        match self {
            Self::JanelaInteira => tela.map(AvailableSpace::Definite),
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
        let Some(mut conteudo) = self.conteudo.take() else {
            return;
        };
        let tela = janela.viewport_size();
        let tamanho = conteudo.layout_as_root(self.posicao.espaco(alvo, tela), janela, cx);
        let origem = self.posicao.origem(alvo, tamanho, tela);
        janela.defer_draw(conteudo, origem, self.camada as usize, None);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspetor: Option<&InspectorElementId>,
        _alvo: Bounds<Pixels>,
        _pedido: &mut (),
        _preparo: &mut (),
        _janela: &mut Window,
        _cx: &mut App,
    ) {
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
    fn nunca_sai_da_janela() {
        let ponto = Posicao::Ponto(point(px(390.0), px(290.0)));
        let origem = ponto.origem(botao(0.0, 0.0), menu(), TELA);
        assert_eq!(origem, point(px(212.0), px(192.0)));
    }
}
