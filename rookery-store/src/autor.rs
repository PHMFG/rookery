#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Porta {
    Tela,
    Terminal,
    Manutencao,
}

impl Porta {
    pub(crate) const fn codigo(self) -> u8 {
        match self {
            Self::Tela => 1,
            Self::Terminal => 2,
            Self::Manutencao => 3,
        }
    }

    pub(crate) const fn do_codigo(codigo: u8) -> Self {
        match codigo {
            2 => Self::Terminal,
            3 => Self::Manutencao,
            _ => Self::Tela,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Autor {
    pub(crate) app: String,
    pub(crate) porta: Porta,
}

impl Autor {
    pub fn tela(app: impl Into<String>) -> Self {
        Self::novo(app, Porta::Tela)
    }

    pub fn terminal(app: impl Into<String>) -> Self {
        Self::novo(app, Porta::Terminal)
    }

    pub fn manutencao(app: impl Into<String>) -> Self {
        Self::novo(app, Porta::Manutencao)
    }

    fn novo(app: impl Into<String>, porta: Porta) -> Self {
        Self {
            app: app.into(),
            porta,
        }
    }
}
