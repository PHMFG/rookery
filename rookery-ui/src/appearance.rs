use std::borrow::Cow;
use std::cell::Cell;
use std::time::Instant;

use gpui::{
    App, FontWeight, Global, Hsla, Pixels, Result, Styled, Window, WindowAppearance, px, relative,
};
use rookery_tokens::{Brand, Color, ColorMode, FAMILY, Theme, TypeStyle, curve, duration};

use crate::glyph::Glifo;
use crate::motion::clock::{self, agora, parado};
use crate::motion::front::Lado;
use crate::motion::playback::Marcha;
use crate::{editor, keyboard, mosaic, number_field, search_box, stage, suggest_field};

const FONTES: [&[u8]; 2] = [
    include_bytes!("../fonts/Sora-Regular.ttf"),
    include_bytes!("../fonts/Sora-SemiBold.ttf"),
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
    fn fixo(modo: ColorMode) -> Self {
        match modo {
            ColorMode::Light => Self::Claro,
            ColorMode::Dark => Self::Escuro,
        }
    }

    fn da_janela(self) -> Option<WindowAppearance> {
        match self {
            Self::DoSistema => None,
            Self::Claro => Some(WindowAppearance::Light),
            Self::Escuro => Some(WindowAppearance::Dark),
        }
    }

    fn modo(self, do_sistema: WindowAppearance) -> ColorMode {
        match self {
            Self::DoSistema => modo_da_janela(do_sistema),
            Self::Claro => ColorMode::Light,
            Self::Escuro => ColorMode::Dark,
        }
    }
}

fn modo_da_janela(aparencia: WindowAppearance) -> ColorMode {
    match aparencia {
        WindowAppearance::Light | WindowAppearance::VibrantLight => ColorMode::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ColorMode::Dark,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Noite {
    pub antes: Theme,
    pub marcha: Marcha,
}

#[derive(Clone, Copy)]
pub(crate) struct Revoada {
    pub antes: Theme,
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
    tema: Theme,
    papel: Papel,
}

struct Aparencia {
    marca: Brand,
    aspecto: Option<Aspecto>,
    tema: Theme,
    glifo: Glifo,
    noite: Option<Noite>,
    revoada: Option<Revoada>,
    cena: Cell<Option<Cena>>,
}

impl Global for Aparencia {}

impl Aparencia {
    fn tema(&self, cx: &App) -> Theme {
        if let Some(cena) = self.cena.get() {
            return cena.tema;
        }
        match self.revoada {
            Some(revoada) if revoada.marcha.andado(curve::S, agora(cx)) < TEXTO_TROCA_NO_MEIO => {
                revoada.antes
            }
            Some(_) | None => self.tema,
        }
    }
}

pub trait ComTema {
    fn tema(&self) -> Theme;
}

impl ComTema for App {
    fn tema(&self) -> Theme {
        self.global::<Aparencia>().tema(self)
    }
}

pub fn iniciar(cx: &mut App, marca: Brand, modo: ColorMode) -> Result<()> {
    cx.text_system()
        .add_fonts(FONTES.map(Cow::Borrowed).to_vec())?;
    cx.set_global(Aparencia {
        marca,
        aspecto: None,
        tema: Theme::new(&marca, modo),
        glifo: Glifo::TORRE,
        noite: None,
        revoada: None,
        cena: Cell::new(None),
    });
    clock::ligar(cx);
    stage::ligar(cx);
    keyboard::ligar(cx);
    editor::ligar(cx);
    number_field::ligar(cx);
    suggest_field::ligar(cx);
    search_box::ligar(cx);
    mosaic::ligar(cx);
    Ok(())
}

pub fn trocar_modo(cx: &mut App, modo: ColorMode) {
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

fn anoitecer(cx: &mut App, modo: ColorMode) {
    let anima = cx.active_window().is_some() && !parado(cx);
    let marcha = Marcha::nova(duration::CROSSING, agora(cx));
    let aparencia = cx.global_mut::<Aparencia>();
    if modo == aparencia.tema.mode {
        return;
    }
    aparencia.noite = anima.then_some(Noite {
        antes: aparencia.tema,
        marcha,
    });
    aparencia.tema = Theme::new(&aparencia.marca, modo);
    cx.refresh_windows();
}

pub fn trocar_marca(cx: &mut App, marca: Brand, glifo: Glifo) {
    let anima = cx.active_window().is_some() && !parado(cx);
    let marcha = Marcha::nova(duration::CROSSING, agora(cx));
    let aparencia = cx.global_mut::<Aparencia>();
    aparencia.revoada = anima.then_some(Revoada {
        antes: aparencia.tema,
        glifo_antes: aparencia.glifo,
        marcha,
    });
    aparencia.marca = marca;
    aparencia.glifo = glifo;
    aparencia.tema = Theme::new(&marca, aparencia.tema.mode);
    cx.refresh_windows();
}

pub fn trocar_glifo(cx: &mut App, glifo: Glifo) {
    cx.global_mut::<Aparencia>().glifo = glifo;
    cx.refresh_windows();
}

pub(crate) fn glifo(cx: &App) -> Glifo {
    cx.global::<Aparencia>().glifo
}

pub(crate) fn tema_final(cx: &App) -> Theme {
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
    match noite.antes.mode {
        ColorMode::Light => Lado::Baixo,
        ColorMode::Dark => Lado::Cima,
    }
}

pub(crate) fn em_cena<R>(
    tema: Theme,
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

pub fn tinta(cor: Color) -> Hsla {
    gpui::rgba(cor.rgba()).into()
}

pub(crate) fn com_estilo<E: Styled>(elemento: E, estilo: TypeStyle) -> E {
    elemento
        .font_family(FAMILY)
        .font_weight(FontWeight(f32::from(estilo.weight)))
        .text_size(tamanho(estilo))
        .line_height(relative(estilo.line_height))
}

fn tamanho(estilo: TypeStyle) -> Pixels {
    px(estilo.size)
}

#[cfg(test)]
mod testes {
    use gpui::{Empty, TestAppContext, VisualTestContext};

    use super::*;

    fn com_modo(cx: &mut TestAppContext, modo: ColorMode) -> &mut VisualTestContext {
        cx.update(|cx| iniciar(cx, Brand::NEUTRAL, modo))
            .expect("as fontes vêm no pacote");
        cx.add_window_view(|janela, cx| {
            acompanhar_sistema(janela, cx);
            Empty
        })
        .1
    }

    fn modo(cx: &mut VisualTestContext) -> ColorMode {
        cx.update(|_, cx| cx.tema().mode)
    }

    #[test]
    fn o_aspecto_do_sistema_segue_a_janela_e_o_fixo_nao() {
        use WindowAppearance::{Dark, Light, VibrantDark, VibrantLight};
        for (do_mac, esperado) in [
            (Light, ColorMode::Light),
            (VibrantLight, ColorMode::Light),
            (Dark, ColorMode::Dark),
            (VibrantDark, ColorMode::Dark),
        ] {
            assert_eq!(Aspecto::DoSistema.modo(do_mac), esperado);
            assert_eq!(Aspecto::Claro.modo(do_mac), ColorMode::Light);
            assert_eq!(Aspecto::Escuro.modo(do_mac), ColorMode::Dark);
        }
    }

    #[gpui::test]
    fn abrir_uma_janela_nao_muda_o_modo_que_o_app_fixou(cx: &mut TestAppContext) {
        let cx = com_modo(cx, ColorMode::Dark);
        assert_eq!(modo(cx), ColorMode::Dark);
    }

    #[gpui::test]
    fn trocar_o_modo_so_escolhe_um_aspecto_para_quem_ja_tinha_escolhido(cx: &mut TestAppContext) {
        let cx = com_modo(cx, ColorMode::Light);
        let aspecto = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                trocar_modo(cx, ColorMode::Dark);
                cx.global::<Aparencia>().aspecto
            })
        };
        assert_eq!(aspecto(cx), None);
        cx.update(|_, cx| trocar_aspecto(cx, Aspecto::DoSistema));
        assert_eq!(aspecto(cx), Some(Aspecto::Escuro));
    }

    #[gpui::test]
    fn do_fixo_para_o_do_sistema_e_de_volta(cx: &mut TestAppContext) {
        let cx = com_modo(cx, ColorMode::Dark);
        cx.update(|_, cx| trocar_aspecto(cx, Aspecto::DoSistema));
        assert_eq!(modo(cx), ColorMode::Light);
        cx.update(|_, cx| trocar_modo(cx, ColorMode::Dark));
        cx.update(|janela, cx| conferir(janela, cx));
        assert_eq!(modo(cx), ColorMode::Dark);
    }
}
