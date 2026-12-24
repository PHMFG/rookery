use std::borrow::Cow;
use std::cell::Cell;
use std::time::Instant;

use gpui::{
    App, FontWeight, Global, Hsla, Pixels, Result, Styled, Window, WindowAppearance, px, relative,
};
use rookery_tokens::{Cor, Estilo, FAMILIA, Marca, Modo, Tema, curva, tempo};

use crate::glifo::Glifo;
use crate::movimento::compasso::{self, agora, parado};
use crate::movimento::frente::Lado;
use crate::movimento::marcha::Marcha;
use crate::{busca, campo_com_sugestoes, campo_numerico, editor, mosaico, palco, teclado};

const FONTES: [&[u8]; 2] = [
    include_bytes!("../fontes/Sora-Regular.ttf"),
    include_bytes!("../fontes/Sora-SemiBold.ttf"),
];
const TEXTO_TROCA_NO_MEIO: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aspecto {
    #[default]
    DoSistema,
    Claro,
    Escuro,
}

impl Aspecto {
    fn fixo(modo: Modo) -> Self {
        match modo {
            Modo::Claro => Self::Claro,
            Modo::Escuro => Self::Escuro,
        }
    }

    fn da_janela(self) -> Option<WindowAppearance> {
        match self {
            Self::DoSistema => None,
            Self::Claro => Some(WindowAppearance::Light),
            Self::Escuro => Some(WindowAppearance::Dark),
        }
    }

    fn modo(self, do_sistema: WindowAppearance) -> Modo {
        match self {
            Self::DoSistema => modo_da_janela(do_sistema),
            Self::Claro => Modo::Claro,
            Self::Escuro => Modo::Escuro,
        }
    }
}

fn modo_da_janela(aparencia: WindowAppearance) -> Modo {
    match aparencia {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Modo::Claro,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Modo::Escuro,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Noite {
    pub antes: Tema,
    pub marcha: Marcha,
}

#[derive(Clone, Copy)]
pub(crate) struct Revoada {
    pub antes: Tema,
    pub glifo_antes: Glifo,
    pub marcha: Marcha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Papel {
    Vivo,
    Fantasma,
}

#[derive(Clone, Copy)]
struct Cena {
    tema: Tema,
    papel: Papel,
}

struct Aparencia {
    marca: Marca,
    aspecto: Option<Aspecto>,
    tema: Tema,
    glifo: Glifo,
    noite: Option<Noite>,
    revoada: Option<Revoada>,
    cena: Cell<Option<Cena>>,
}

impl Global for Aparencia {}

impl Aparencia {
    fn tema(&self, cx: &App) -> Tema {
        if let Some(cena) = self.cena.get() {
            return cena.tema;
        }
        match self.revoada {
            Some(revoada) if revoada.marcha.andado(curva::S, agora(cx)) < TEXTO_TROCA_NO_MEIO => {
                revoada.antes
            }
            Some(_) | None => self.tema,
        }
    }
}

pub trait ComTema {
    fn tema(&self) -> Tema;
}

impl ComTema for App {
    fn tema(&self) -> Tema {
        self.global::<Aparencia>().tema(self)
    }
}

pub fn iniciar(cx: &mut App, marca: Marca, modo: Modo) -> Result<()> {
    cx.text_system()
        .add_fonts(FONTES.map(Cow::Borrowed).to_vec())?;
    cx.set_global(Aparencia {
        marca,
        aspecto: None,
        tema: Tema::novo(&marca, modo),
        glifo: Glifo::TORRE,
        noite: None,
        revoada: None,
        cena: Cell::new(None),
    });
    compasso::ligar(cx);
    palco::ligar(cx);
    teclado::ligar(cx);
    editor::ligar(cx);
    campo_numerico::ligar(cx);
    campo_com_sugestoes::ligar(cx);
    busca::ligar(cx);
    mosaico::ligar(cx);
    Ok(())
}

pub fn trocar_modo(cx: &mut App, modo: Modo) {
    match cx.global::<Aparencia>().aspecto {
        Some(_) => trocar_aspecto(cx, Aspecto::fixo(modo)),
        None => anoitecer(cx, modo),
    }
}

pub fn trocar_aspecto(cx: &mut App, aspecto: Aspecto) {
    cx.global_mut::<Aparencia>().aspecto = Some(aspecto);
    cx.set_window_appearance(aspecto.da_janela());
    anoitecer(cx, aspecto.modo(cx.window_appearance()));
}

pub fn acompanhar_sistema(janela: &Window, cx: &mut App) {
    conferir(janela, cx);
    janela
        .observe_window_appearance(|janela, cx| conferir(janela, cx))
        .detach();
}

fn conferir(janela: &Window, cx: &mut App) {
    if let Some(aspecto) = cx.global::<Aparencia>().aspecto {
        anoitecer(cx, aspecto.modo(janela.appearance()));
    }
}

fn anoitecer(cx: &mut App, modo: Modo) {
    let anima = cx.active_window().is_some() && !parado(cx);
    let marcha = Marcha::nova(tempo::TRAVESSIA, agora(cx));
    let aparencia = cx.global_mut::<Aparencia>();
    if modo == aparencia.tema.modo {
        return;
    }
    aparencia.noite = anima.then_some(Noite {
        antes: aparencia.tema,
        marcha,
    });
    aparencia.tema = Tema::novo(&aparencia.marca, modo);
    cx.refresh_windows();
}

pub fn trocar_marca(cx: &mut App, marca: Marca, glifo: Glifo) {
    let anima = cx.active_window().is_some() && !parado(cx);
    let marcha = Marcha::nova(tempo::TRAVESSIA, agora(cx));
    let aparencia = cx.global_mut::<Aparencia>();
    aparencia.revoada = anima.then_some(Revoada {
        antes: aparencia.tema,
        glifo_antes: aparencia.glifo,
        marcha,
    });
    aparencia.marca = marca;
    aparencia.glifo = glifo;
    aparencia.tema = Tema::novo(&marca, aparencia.tema.modo);
    cx.refresh_windows();
}

pub fn trocar_glifo(cx: &mut App, glifo: Glifo) {
    cx.global_mut::<Aparencia>().glifo = glifo;
    cx.refresh_windows();
}

pub(crate) fn glifo(cx: &App) -> Glifo {
    cx.global::<Aparencia>().glifo
}

pub(crate) fn tema_final(cx: &App) -> Tema {
    cx.global::<Aparencia>().tema
}

fn em_curso(marcha: &Marcha, agora: Instant) -> bool {
    !marcha.acabou(agora)
}

pub(crate) fn noite(cx: &App) -> Option<Noite> {
    let agora = agora(cx);
    cx.global::<Aparencia>()
        .noite
        .filter(|noite| em_curso(&noite.marcha, agora))
}

pub(crate) fn revoada(cx: &App) -> Option<Revoada> {
    let agora = agora(cx);
    cx.global::<Aparencia>()
        .revoada
        .filter(|revoada| em_curso(&revoada.marcha, agora))
}

pub(crate) fn lado_da_noite(noite: &Noite) -> Lado {
    match noite.antes.modo {
        Modo::Claro => Lado::Baixo,
        Modo::Escuro => Lado::Cima,
    }
}

pub(crate) fn em_cena<R>(
    tema: Tema,
    papel: Papel,
    cx: &mut App,
    montar: impl FnOnce(&mut App) -> R,
) -> R {
    let antes = cx
        .global::<Aparencia>()
        .cena
        .replace(Some(Cena { tema, papel }));
    let montado = montar(cx);
    cx.global::<Aparencia>().cena.set(antes);
    montado
}

pub(crate) fn papel(cx: &App) -> Option<Papel> {
    cx.global::<Aparencia>().cena.get().map(|cena| cena.papel)
}

pub fn tinta(cor: Cor) -> Hsla {
    gpui::rgba(cor.rgba()).into()
}

pub(crate) fn com_estilo<E: Styled>(elemento: E, estilo: Estilo) -> E {
    elemento
        .font_family(FAMILIA)
        .font_weight(FontWeight(f32::from(estilo.peso)))
        .text_size(tamanho(estilo))
        .line_height(relative(estilo.linha))
}

fn tamanho(estilo: Estilo) -> Pixels {
    px(estilo.tamanho)
}

#[cfg(test)]
mod testes {
    use gpui::{Empty, TestAppContext, VisualTestContext};

    use super::*;

    fn com_modo(cx: &mut TestAppContext, modo: Modo) -> &mut VisualTestContext {
        cx.update(|cx| iniciar(cx, Marca::NEUTRA, modo))
            .expect("as fontes vêm no pacote");
        cx.add_window_view(|janela, cx| {
            acompanhar_sistema(janela, cx);
            Empty
        })
        .1
    }

    fn modo(cx: &mut VisualTestContext) -> Modo {
        cx.update(|_, cx| cx.tema().modo)
    }

    #[test]
    fn o_aspecto_do_sistema_segue_a_janela_e_o_fixo_nao() {
        use WindowAppearance::{Dark, Light, VibrantDark, VibrantLight};
        for (do_mac, esperado) in [
            (Light, Modo::Claro),
            (VibrantLight, Modo::Claro),
            (Dark, Modo::Escuro),
            (VibrantDark, Modo::Escuro),
        ] {
            assert_eq!(Aspecto::DoSistema.modo(do_mac), esperado);
            assert_eq!(Aspecto::Claro.modo(do_mac), Modo::Claro);
            assert_eq!(Aspecto::Escuro.modo(do_mac), Modo::Escuro);
        }
    }

    #[gpui::test]
    fn abrir_uma_janela_nao_muda_o_modo_que_o_app_fixou(cx: &mut TestAppContext) {
        let cx = com_modo(cx, Modo::Escuro);
        assert_eq!(modo(cx), Modo::Escuro);
    }

    #[gpui::test]
    fn trocar_o_modo_so_escolhe_um_aspecto_para_quem_ja_tinha_escolhido(cx: &mut TestAppContext) {
        let cx = com_modo(cx, Modo::Claro);
        let aspecto = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                trocar_modo(cx, Modo::Escuro);
                cx.global::<Aparencia>().aspecto
            })
        };
        assert_eq!(aspecto(cx), None);
        cx.update(|_, cx| trocar_aspecto(cx, Aspecto::DoSistema));
        assert_eq!(aspecto(cx), Some(Aspecto::Escuro));
    }

    #[gpui::test]
    fn do_fixo_para_o_do_sistema_e_de_volta(cx: &mut TestAppContext) {
        let cx = com_modo(cx, Modo::Escuro);
        cx.update(|_, cx| trocar_aspecto(cx, Aspecto::DoSistema));
        assert_eq!(modo(cx), Modo::Claro);
        cx.update(|_, cx| trocar_modo(cx, Modo::Escuro));
        cx.update(|janela, cx| conferir(janela, cx));
        assert_eq!(modo(cx), Modo::Escuro);
    }
}
