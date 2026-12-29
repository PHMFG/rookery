use crate::Color;

pub mod neutral {
    use crate::Color;

    pub const N0: Color = Color::hex(0xFFFFFF);
    pub const N50: Color = Color::hex(0xF5F5F5);
    pub const N100: Color = Color::hex(0xEFEFEF);
    pub const N200: Color = Color::hex(0xE4E4E4);
    pub const N300: Color = Color::hex(0xBDBDBD);
    pub const N400: Color = Color::hex(0x9A9A9A);
    pub const N450: Color = Color::hex(0x8A8A8A);
    pub const N500: Color = Color::hex(0x696969);
    pub const N600: Color = Color::hex(0x545454);
    pub const N675: Color = Color::hex(0x393939);
    pub const N700: Color = Color::hex(0x333333);
    pub const N775: Color = Color::hex(0x2C2C2C);
    pub const N825: Color = Color::hex(0x222222);
    pub const N875: Color = Color::hex(0x1A1A1A);
    pub const N900: Color = Color::hex(0x131313);
    pub const N950: Color = Color::hex(0x0A0A0A);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chrome {
    pub background: Color,
    pub text: Color,
    pub text_medium: Color,
    pub hover: Color,
    pub outline: Color,
    pub active: Color,
    pub active_count: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    pub background: Color,
    pub hover: Color,
    pub on_accent: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brand {
    pub accent_light: Accent,
    pub accent_dark: Accent,
    pub text_light: Color,
    pub text_dark: Color,
    pub soft_light: Color,
    pub soft_dark: Color,
    pub chrome_light: Chrome,
    pub chrome_dark: Chrome,
}

impl Brand {
    pub const NEUTRAL: Self = Self {
        accent_light: Accent {
            background: neutral::N900,
            hover: neutral::N700,
            on_accent: neutral::N0,
        },
        accent_dark: Accent {
            background: neutral::N0,
            hover: neutral::N200,
            on_accent: neutral::N900,
        },
        text_light: neutral::N900,
        text_dark: neutral::N0,
        soft_light: neutral::N100,
        soft_dark: neutral::N775,
        chrome_light: Chrome {
            background: neutral::N900,
            text: neutral::N0,
            text_medium: neutral::N300,
            hover: neutral::N700,
            outline: neutral::N900,
            active: neutral::N0,
            active_count: neutral::N500,
        },
        chrome_dark: Chrome {
            background: neutral::N900,
            text: neutral::N0,
            text_medium: neutral::N300,
            hover: neutral::N700,
            outline: neutral::N900,
            active: neutral::N675,
            active_count: neutral::N300,
        },
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Backgrounds {
    pub panel: Color,
    pub inset: Color,
    pub control: Color,
    pub control_hover: Color,
    pub floating: Color,
    pub inverse: Color,
    pub veil: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextColors {
    pub strong: Color,
    pub medium: Color,
    pub weak: Color,
    pub inverse: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Borders {
    pub subtle: Color,
    pub strong: Color,
    pub swatch: Color,
    pub panel: Option<Color>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Badge {
    pub background: Color,
    pub text: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signals {
    pub error: Color,
    pub ok: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub mode: ColorMode,
    pub background: Backgrounds,
    pub text: TextColors,
    pub border: Borders,
    pub badge: Badge,
    pub signal: Signals,
    pub accent: Color,
    pub accent_hover: Color,
    pub on_accent: Color,
    pub accent_text: Color,
    pub soft: Color,
    pub chrome: Chrome,
}

impl Theme {
    pub const fn new(brand: &Brand, mode: ColorMode) -> Self {
        match mode {
            ColorMode::Light => Self::light(brand),
            ColorMode::Dark => Self::dark(brand),
        }
    }

    pub const fn with_more_contrast(mut self) -> Self {
        self.text.weak = self.text.medium;
        self.border.subtle = self.border.strong;
        self.border.panel = Some(self.border.strong);
        self
    }

    const fn light(brand: &Brand) -> Self {
        Self {
            mode: ColorMode::Light,
            background: Backgrounds {
                panel: neutral::N0,
                inset: neutral::N50,
                control: neutral::N100,
                control_hover: neutral::N200,
                floating: neutral::N0,
                inverse: neutral::N900,
                veil: neutral::N950.with_opacity(45),
            },
            text: TextColors {
                strong: neutral::N900,
                medium: neutral::N600,
                weak: neutral::N500,
                inverse: neutral::N0,
            },
            border: Borders {
                subtle: neutral::N200,
                strong: neutral::N450,
                swatch: neutral::N900,
                panel: None,
            },
            badge: Badge {
                background: neutral::N900,
                text: neutral::N0,
            },
            signal: Signals {
                error: Color::hex(0xC8102E),
                ok: Color::hex(0x1A7A25),
            },
            accent: brand.accent_light.background,
            accent_hover: brand.accent_light.hover,
            on_accent: brand.accent_light.on_accent,
            accent_text: brand.text_light,
            soft: brand.soft_light,
            chrome: brand.chrome_light,
        }
    }

    const fn dark(brand: &Brand) -> Self {
        Self {
            mode: ColorMode::Dark,
            background: Backgrounds {
                panel: neutral::N875,
                inset: neutral::N825,
                control: neutral::N775,
                control_hover: neutral::N675,
                floating: neutral::N825,
                inverse: neutral::N0,
                veil: neutral::N950.with_opacity(45),
            },
            text: TextColors {
                strong: neutral::N0,
                medium: neutral::N300,
                weak: neutral::N400,
                inverse: neutral::N900,
            },
            border: Borders {
                subtle: neutral::N700,
                strong: neutral::N450,
                swatch: neutral::N450,
                panel: None,
            },
            badge: Badge {
                background: neutral::N900,
                text: neutral::N0,
            },
            signal: Signals {
                error: Color::hex(0xFF7D8A),
                ok: Color::hex(0x39C946),
            },
            accent: brand.accent_dark.background,
            accent_hover: brand.accent_dark.hover,
            on_accent: brand.accent_dark.on_accent,
            accent_text: brand.text_dark,
            soft: brand.soft_dark,
            chrome: brand.chrome_dark,
        }
    }
}
