#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Screen,
    Terminal,
    Maintenance,
}

impl Channel {
    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Screen => 1,
            Self::Terminal => 2,
            Self::Maintenance => 3,
        }
    }

    pub(crate) const fn from_code(code: u8) -> Self {
        match code {
            2 => Self::Terminal,
            3 => Self::Maintenance,
            _ => Self::Screen,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    pub(crate) app: String,
    pub(crate) channel: Channel,
}

impl Author {
    pub fn screen(app: impl Into<String>) -> Self {
        Self::new(app, Channel::Screen)
    }

    pub fn terminal(app: impl Into<String>) -> Self {
        Self::new(app, Channel::Terminal)
    }

    pub fn maintenance(app: impl Into<String>) -> Self {
        Self::new(app, Channel::Maintenance)
    }

    fn new(app: impl Into<String>, channel: Channel) -> Self {
        Self {
            app: app.into(),
            channel,
        }
    }
}
