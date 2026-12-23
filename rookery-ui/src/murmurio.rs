use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point,
    px,
};
use rookery_tokens::{Cor, celula, curva, espaco, frente, raio, tempo, texto};

use crate::aparencia::ComTema;
use crate::chegada::Carga;
use crate::espera::{Demora, Paciencia};
use crate::movimento::bando::{AVES, ave, sorte};
use crate::movimento::compasso::{agora, esperando, na_batida, parado};
use crate::movimento::curva::trecho;
use crate::movimento::faixas::Celula;
use crate::movimento::frente::Avanco;
use crate::movimento::marcha::{Marcha, batidas, volta};
use crate::movimento::pintura::{grade_de, pintar_celula, pintar_celulas, pintar_liso};
use crate::peca::parte;
use crate::texto::Texto;

const COMECAM_A_SUMIR: f32 = 0.3;

struct Revoar {
    carga: Carga,
    marcha: Option<Marcha>,
    ultima_volta: f32,
}

impl Revoar {
    fn mudar(&mut self, carga: Carga, agora: Instant, parado: bool) {
        if carga != self.carga {
            let abriu = carga == Carga::Pronta && !parado;
            self.marcha = abriu.then(|| Marcha::nova(tempo::CONTEUDO, agora));
            self.carga = carga;
        }
        self.marcha = self.marcha.filter(|marcha| !marcha.acabou(agora));
    }
}

fn na_volta(decorrido: Duration) -> f32 {
    volta(decorrido, tempo::ESPERA) as f32 / batidas(tempo::ESPERA) as f32
}

fn pintar_bando(area: Bounds<Pixels>, volta: f32, abertura: f32, cor: Cor, janela: &mut Window) {
    let em_celulas = |tamanho: Pixels, parte: f32| {
        let metade = f32::from(tamanho) / 2.0;
        px(((metade + metade * parte) / celula::MOVIMENTO).floor() * celula::MOVIMENTO)
    };
    let foram = trecho(abertura, COMECAM_A_SUMIR, 1.0);
    for numero in (0..AVES).filter(|numero| sorte(*numero) >= foram) {
        let (x, y) = ave(numero, volta, abertura);
        let lugar = area.origin
            + point(
                em_celulas(area.size.width, x),
                em_celulas(area.size.height, y),
            );
        if area.contains(&lugar) {
            pintar_celula(lugar, cor, janela);
        }
    }
}

#[derive(IntoElement)]
pub struct Murmurio {
    id: ElementId,
    carga: Carga,
    passo: SharedString,
    imagem: AnyElement,
}

impl Murmurio {
    pub fn novo(
        id: impl Into<ElementId>,
        carga: Carga,
        passo: impl Into<SharedString>,
        imagem: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            carga,
            passo: passo.into(),
            imagem: imagem.into_any_element(),
        }
    }
}

impl RenderOnce for Murmurio {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let carga = self.carga;
        let paciencia = Demora::da(parte(&self.id, "demora"), janela, cx);
        let revoar = janela.use_keyed_state(self.id, cx, |_, _| Revoar {
            carga,
            marcha: None,
            ultima_volta: 0.0,
        });
        let tema = cx.tema();
        let (fundo, aves) = (tema.fundo.controle, tema.texto_acento);
        let bando = canvas(
            |_, _, _| (),
            move |area, (), janela, cx| {
                let (agora, parado) = (agora(cx), parado(cx));
                let (marcha, ultima) = revoar.update(cx, |revoar, _| {
                    revoar.mudar(carga, agora, parado);
                    (revoar.marcha, revoar.ultima_volta)
                });
                if let Some(marcha) = marcha {
                    let grade = grade_de(area);
                    let meio = (grade.0 as f32 / 2.0, grade.1 as f32 / 2.0);
                    let andado = marcha.andado(curva::FREADA, agora);
                    let abriu = Avanco::do_ponto(meio, frente::MEDIA, andado).na(grade);
                    let coberta = |celula: Celula| !abriu(celula);
                    pintar_celulas(area, raio::CONTROLE, fundo, coberta, janela);
                    pintar_bando(area, ultima, andado, aves, janela);
                    na_batida(marcha.proxima(agora), janela, cx);
                } else if carga == Carga::Esperando {
                    pintar_liso(area, raio::CONTROLE, fundo, janela);
                    if let Some(decorrido) = esperando(janela, cx) {
                        let volta = na_volta(decorrido);
                        revoar.update(cx, |revoar, _| revoar.ultima_volta = volta);
                        pintar_bando(area, volta, 0.0, aves, janela);
                    }
                }
            },
        );
        let explica = carga == Carga::Esperando && paciencia == Paciencia::Explicar;
        let desenho = div().id("murmurio").relative().size_full();
        let desenho = match carga {
            Carga::Esperando => desenho.role(Role::Status).aria_label(self.passo.clone()),
            Carga::Pronta => desenho,
        };
        desenho
            .child(self.imagem)
            .child(bando.absolute().inset(px(0.0)))
            .children(explica.then(|| {
                div()
                    .absolute()
                    .left(px(espaco::E12))
                    .bottom(px(espaco::E12))
                    .child(
                        Texto::novo(self.passo, texto::ROTULO_PEQUENO)
                            .mudo()
                            .cor(tema.texto.medio),
                    )
            }))
    }
}
