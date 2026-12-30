use std::borrow::Cow;
use std::cell::Cell;
use std::time::Instant;

use gpui::{
    App, FontWeight, Global, Hsla, Rems, Result, Styled, Window, WindowAppearance, relative,
};
use rookery_tokens::{Brand, Color, ColorMode, FAMILY, Theme, TypeStyle, curve, duration};

use crate::glyph::Glyph;
use crate::motion::clock::{self, now, still};
use crate::motion::front::Side;
use crate::motion::playback::Timeline;
use crate::scale::scaled;
use crate::{
    editor, keyboard, mosaic, number_field, search_box, stage, suggest_field, system, text_size,
};

const FONTS: [&[u8]; 2] = [
    include_bytes!("../fonts/Sora-Regular.ttf"),
    include_bytes!("../fonts/Sora-SemiBold.ttf"),
];
const TEXT_SWAPS_AT_MIDPOINT: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    fn fixed(mode: ColorMode) -> Self {
        match mode {
            ColorMode::Light => Self::Light,
            ColorMode::Dark => Self::Dark,
        }
    }

    fn window_appearance(self) -> Option<WindowAppearance> {
        match self {
            Self::System => None,
            Self::Light => Some(WindowAppearance::Light),
            Self::Dark => Some(WindowAppearance::Dark),
        }
    }

    fn mode(self, from_system: WindowAppearance) -> ColorMode {
        match self {
            Self::System => mode_of_window(from_system),
            Self::Light => ColorMode::Light,
            Self::Dark => ColorMode::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contrast {
    #[default]
    System,
    Standard,
    Increased,
}

impl Contrast {
    fn is_increased(self) -> bool {
        match self {
            Self::System => system::increases_contrast(),
            Self::Standard => false,
            Self::Increased => true,
        }
    }
}

fn mode_of_window(appearance: WindowAppearance) -> ColorMode {
    if system::increases_contrast() && system::is_dark() {
        return ColorMode::Dark;
    }
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => ColorMode::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ColorMode::Dark,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Nightfall {
    pub before: Theme,
    pub timeline: Timeline,
}

#[derive(Clone, Copy)]
pub(crate) struct GlyphFlight {
    pub before: Theme,
    pub glyph_before: Glyph,
    pub timeline: Timeline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StagePart {
    Live,
    Ghost,
}

#[derive(Clone, Copy)]
struct Scene {
    theme: Theme,
    stage_part: StagePart,
}

struct Look {
    brand: Brand,
    appearance: Option<Appearance>,
    contrast: Contrast,
    theme: Theme,
    glyph: Glyph,
    nightfall: Option<Nightfall>,
    glyph_flight: Option<GlyphFlight>,
    scene: Cell<Option<Scene>>,
}

impl Global for Look {}

impl Look {
    fn paint(&mut self, mode: ColorMode) {
        let theme = Theme::new(&self.brand, mode);
        self.theme = if self.contrast.is_increased() {
            theme.with_more_contrast()
        } else {
            theme
        };
    }

    fn theme(&self, cx: &App) -> Theme {
        if let Some(scene) = self.scene.get() {
            return scene.theme;
        }
        match self.glyph_flight {
            Some(glyph_flight)
                if glyph_flight.timeline.progress(curve::S, now(cx)) < TEXT_SWAPS_AT_MIDPOINT =>
            {
                glyph_flight.before
            }
            Some(_) | None => self.theme,
        }
    }
}

pub trait ThemeExt {
    fn theme(&self) -> Theme;
}

impl ThemeExt for App {
    fn theme(&self) -> Theme {
        self.global::<Look>().theme(self)
    }
}

pub fn init(cx: &mut App, brand: Brand, mode: ColorMode) -> Result<()> {
    cx.text_system()
        .add_fonts(FONTS.map(Cow::Borrowed).to_vec())?;
    let mut look = Look {
        brand,
        appearance: None,
        contrast: Contrast::System,
        theme: Theme::new(&brand, mode),
        glyph: Glyph::TOWER,
        nightfall: None,
        glyph_flight: None,
        scene: Cell::new(None),
    };
    look.paint(mode);
    cx.set_global(look);
    clock::register(cx);
    stage::register(cx);
    text_size::register(cx);
    keyboard::register(cx);
    editor::register(cx);
    number_field::register(cx);
    suggest_field::register(cx);
    search_box::register(cx);
    mosaic::register(cx);
    Ok(())
}

pub fn set_color_mode(cx: &mut App, mode: ColorMode) {
    match cx.global::<Look>().appearance {
        Some(_) => set_appearance(cx, Appearance::fixed(mode)),
        None => start_nightfall(cx, mode),
    }
}

pub fn set_appearance(cx: &mut App, appearance: Appearance) {
    cx.global_mut::<Look>().appearance = Some(appearance);
    cx.set_window_appearance(appearance.window_appearance());
    start_nightfall(cx, appearance.mode(cx.window_appearance()));
}

pub fn set_contrast(cx: &mut App, contrast: Contrast) {
    cx.global_mut::<Look>().contrast = contrast;
    check_contrast(cx);
}

fn check_contrast(cx: &mut App) {
    let look = cx.global_mut::<Look>();
    let before = look.theme;
    look.paint(before.mode);
    if look.theme != before {
        cx.refresh_windows();
    }
}

pub fn follow_system(window: &Window, cx: &mut App) {
    check(window, cx);
    window
        .observe_window_appearance(|window, cx| check(window, cx))
        .detach();
}

fn check(window: &Window, cx: &mut App) {
    check_contrast(cx);
    if let Some(appearance) = cx.global::<Look>().appearance {
        start_nightfall(cx, appearance.mode(window.appearance()));
    }
}

fn start_nightfall(cx: &mut App, mode: ColorMode) {
    let animates = cx.active_window().is_some() && !still(cx);
    let timeline = Timeline::new(duration::CROSSING, now(cx));
    let appearance = cx.global_mut::<Look>();
    if mode == appearance.theme.mode {
        return;
    }
    appearance.nightfall = animates.then_some(Nightfall {
        before: appearance.theme,
        timeline,
    });
    appearance.paint(mode);
    cx.refresh_windows();
}

pub fn set_brand(cx: &mut App, brand: Brand, glyph: Glyph) {
    let animates = cx.active_window().is_some() && !still(cx);
    let timeline = Timeline::new(duration::CROSSING, now(cx));
    let appearance = cx.global_mut::<Look>();
    appearance.glyph_flight = animates.then_some(GlyphFlight {
        before: appearance.theme,
        glyph_before: appearance.glyph,
        timeline,
    });
    appearance.brand = brand;
    appearance.glyph = glyph;
    appearance.paint(appearance.theme.mode);
    cx.refresh_windows();
}

pub fn set_glyph(cx: &mut App, glyph: Glyph) {
    cx.global_mut::<Look>().glyph = glyph;
    cx.refresh_windows();
}

pub(crate) fn glyph(cx: &App) -> Glyph {
    cx.global::<Look>().glyph
}

pub(crate) fn final_theme(cx: &App) -> Theme {
    cx.global::<Look>().theme
}

fn running(timeline: &Timeline, now: Instant) -> bool {
    !timeline.finished(now)
}

pub(crate) fn nightfall(cx: &App) -> Option<Nightfall> {
    let now = now(cx);
    cx.global::<Look>()
        .nightfall
        .filter(|nightfall| running(&nightfall.timeline, now))
}

pub(crate) fn glyph_flight(cx: &App) -> Option<GlyphFlight> {
    let now = now(cx);
    cx.global::<Look>()
        .glyph_flight
        .filter(|glyph_flight| running(&glyph_flight.timeline, now))
}

pub(crate) fn nightfall_side(nightfall: &Nightfall) -> Side {
    match nightfall.before.mode {
        ColorMode::Light => Side::Down,
        ColorMode::Dark => Side::Up,
    }
}

pub(crate) fn in_scene<R>(
    theme: Theme,
    stage_part: StagePart,
    cx: &mut App,
    build: impl FnOnce(&mut App) -> R,
) -> R {
    let before = cx
        .global::<Look>()
        .scene
        .replace(Some(Scene { theme, stage_part }));
    let built = build(cx);
    cx.global::<Look>().scene.set(before);
    built
}

pub(crate) fn stage_part(cx: &App) -> Option<StagePart> {
    cx.global::<Look>()
        .scene
        .get()
        .map(|scene| scene.stage_part)
}

pub fn to_hsla(color: Color) -> Hsla {
    gpui::rgba(color.rgba()).into()
}

pub(crate) fn with_style<E: Styled>(element: E, style: TypeStyle) -> E {
    element
        .font_family(FAMILY)
        .font_weight(FontWeight(f32::from(style.weight)))
        .text_size(size(style))
        .line_height(relative(style.line_height))
}

fn size(style: TypeStyle) -> Rems {
    scaled(style.size)
}

#[cfg(test)]
mod tests {
    use gpui::{Empty, TestAppContext, VisualTestContext};

    use super::*;

    fn with_color_mode(cx: &mut TestAppContext, mode: ColorMode) -> &mut VisualTestContext {
        cx.update(|cx| init(cx, Brand::NEUTRAL, mode))
            .expect("the fonts come with the package");
        cx.add_window_view(|window, cx| {
            follow_system(window, cx);
            Empty
        })
        .1
    }

    fn mode(cx: &mut VisualTestContext) -> ColorMode {
        cx.update(|_, cx| cx.theme().mode)
    }

    #[test]
    fn system_appearance_follows_the_window_and_a_fixed_one_does_not() {
        use WindowAppearance::{Dark, Light, VibrantDark, VibrantLight};
        for (from_mac, expected) in [
            (Light, ColorMode::Light),
            (VibrantLight, ColorMode::Light),
            (Dark, ColorMode::Dark),
            (VibrantDark, ColorMode::Dark),
        ] {
            assert_eq!(Appearance::System.mode(from_mac), expected);
            assert_eq!(Appearance::Light.mode(from_mac), ColorMode::Light);
            assert_eq!(Appearance::Dark.mode(from_mac), ColorMode::Dark);
        }
    }

    #[gpui::test]
    fn opening_a_window_keeps_the_mode_the_app_fixed(cx: &mut TestAppContext) {
        let cx = with_color_mode(cx, ColorMode::Dark);
        assert_eq!(mode(cx), ColorMode::Dark);
    }

    #[gpui::test]
    fn changing_the_mode_only_picks_an_appearance_for_those_who_had_already_picked_one(
        cx: &mut TestAppContext,
    ) {
        let cx = with_color_mode(cx, ColorMode::Light);
        let appearance = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                set_color_mode(cx, ColorMode::Dark);
                cx.global::<Look>().appearance
            })
        };
        assert_eq!(appearance(cx), None);
        cx.update(|_, cx| set_appearance(cx, Appearance::System));
        assert_eq!(appearance(cx), Some(Appearance::Dark));
    }

    #[gpui::test]
    fn more_contrast_stays_through_a_new_mode_and_a_new_brand(cx: &mut TestAppContext) {
        let cx = with_color_mode(cx, ColorMode::Light);
        let has_more = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let theme = cx.theme();
                theme == Theme::new(&Brand::NEUTRAL, theme.mode).with_more_contrast()
            })
        };
        cx.update(|_, cx| set_contrast(cx, Contrast::Increased));
        assert!(has_more(cx));
        cx.update(|_, cx| set_color_mode(cx, ColorMode::Dark));
        assert_eq!(mode(cx), ColorMode::Dark);
        assert!(has_more(cx));
        cx.update(|_, cx| set_brand(cx, Brand::NEUTRAL, Glyph::TOWER));
        assert!(has_more(cx));
        cx.update(|window, cx| check(window, cx));
        assert!(has_more(cx));
        cx.update(|_, cx| set_contrast(cx, Contrast::Standard));
        assert!(!has_more(cx));
    }

    #[gpui::test]
    fn from_the_fixed_one_to_the_system_one_and_back(cx: &mut TestAppContext) {
        let cx = with_color_mode(cx, ColorMode::Dark);
        cx.update(|_, cx| set_appearance(cx, Appearance::System));
        assert_eq!(mode(cx), ColorMode::Light);
        cx.update(|_, cx| set_color_mode(cx, ColorMode::Dark));
        cx.update(|window, cx| check(window, cx));
        assert_eq!(mode(cx), ColorMode::Dark);
    }
}
