use crate::Cor;

pub mod neutro {
    use crate::Cor;

    pub const N0: Cor = Cor::hex(0xFFFFFF);
    pub const N50: Cor = Cor::hex(0xF5F5F5);
    pub const N100: Cor = Cor::hex(0xEFEFEF);
    pub const N200: Cor = Cor::hex(0xE4E4E4);
    pub const N300: Cor = Cor::hex(0xBDBDBD);
    pub const N400: Cor = Cor::hex(0x9A9A9A);
    pub const N450: Cor = Cor::hex(0x8A8A8A);
    pub const N500: Cor = Cor::hex(0x696969);
    pub const N600: Cor = Cor::hex(0x545454);
    pub const N675: Cor = Cor::hex(0x393939);
    pub const N700: Cor = Cor::hex(0x333333);
    pub const N775: Cor = Cor::hex(0x2C2C2C);
    pub const N825: Cor = Cor::hex(0x222222);
    pub const N875: Cor = Cor::hex(0x1A1A1A);
    pub const N900: Cor = Cor::hex(0x131313);
    pub const N950: Cor = Cor::hex(0x0A0A0A);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Claro,
    Escuro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chassi {
    pub fundo: Cor,
    pub texto: Cor,
    pub texto_medio: Cor,
    pub hover: Cor,
    pub contorno: Cor,
    pub ativo: Cor,
    pub ativo_contagem: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acento {
    pub fundo: Cor,
    pub hover: Cor,
    pub sobre: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marca {
    pub acento_no_claro: Acento,
    pub acento_no_escuro: Acento,
    pub texto_no_claro: Cor,
    pub texto_no_escuro: Cor,
    pub suave_no_claro: Cor,
    pub suave_no_escuro: Cor,
    pub chassi_claro: Chassi,
    pub chassi_escuro: Chassi,
}

impl Marca {
    pub const NEUTRA: Self = Self {
        acento_no_claro: Acento {
            fundo: neutro::N900,
            hover: neutro::N700,
            sobre: neutro::N0,
        },
        acento_no_escuro: Acento {
            fundo: neutro::N0,
            hover: neutro::N200,
            sobre: neutro::N900,
        },
        texto_no_claro: neutro::N900,
        texto_no_escuro: neutro::N0,
        suave_no_claro: neutro::N100,
        suave_no_escuro: neutro::N775,
        chassi_claro: Chassi {
            fundo: neutro::N900,
            texto: neutro::N0,
            texto_medio: neutro::N300,
            hover: neutro::N700,
            contorno: neutro::N900,
            ativo: neutro::N0,
            ativo_contagem: neutro::N500,
        },
        chassi_escuro: Chassi {
            fundo: neutro::N900,
            texto: neutro::N0,
            texto_medio: neutro::N300,
            hover: neutro::N700,
            contorno: neutro::N900,
            ativo: neutro::N675,
            ativo_contagem: neutro::N300,
        },
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fundos {
    pub painel: Cor,
    pub recuo: Cor,
    pub controle: Cor,
    pub controle_hover: Cor,
    pub flutuante: Cor,
    pub inverso: Cor,
    pub veu: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Textos {
    pub forte: Cor,
    pub medio: Cor,
    pub fraco: Cor,
    pub inverso: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bordas {
    pub sutil: Cor,
    pub forte: Cor,
    pub amostra: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selo {
    pub fundo: Cor,
    pub texto: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sinais {
    pub erro: Cor,
    pub ok: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tema {
    pub modo: Modo,
    pub fundo: Fundos,
    pub texto: Textos,
    pub borda: Bordas,
    pub selo: Selo,
    pub sinal: Sinais,
    pub acento: Cor,
    pub acento_hover: Cor,
    pub sobre_acento: Cor,
    pub texto_acento: Cor,
    pub suave: Cor,
    pub chassi: Chassi,
}

impl Tema {
    pub const fn novo(marca: &Marca, modo: Modo) -> Self {
        match modo {
            Modo::Claro => Self::claro(marca),
            Modo::Escuro => Self::escuro(marca),
        }
    }

    const fn claro(marca: &Marca) -> Self {
        Self {
            modo: Modo::Claro,
            fundo: Fundos {
                painel: neutro::N0,
                recuo: neutro::N50,
                controle: neutro::N100,
                controle_hover: neutro::N200,
                flutuante: neutro::N0,
                inverso: neutro::N900,
                veu: neutro::N950.com_opacidade(45),
            },
            texto: Textos {
                forte: neutro::N900,
                medio: neutro::N600,
                fraco: neutro::N500,
                inverso: neutro::N0,
            },
            borda: Bordas {
                sutil: neutro::N200,
                forte: neutro::N450,
                amostra: neutro::N900,
            },
            selo: Selo {
                fundo: neutro::N900,
                texto: neutro::N0,
            },
            sinal: Sinais {
                erro: Cor::hex(0xC8102E),
                ok: Cor::hex(0x1A7A25),
            },
            acento: marca.acento_no_claro.fundo,
            acento_hover: marca.acento_no_claro.hover,
            sobre_acento: marca.acento_no_claro.sobre,
            texto_acento: marca.texto_no_claro,
            suave: marca.suave_no_claro,
            chassi: marca.chassi_claro,
        }
    }

    const fn escuro(marca: &Marca) -> Self {
        Self {
            modo: Modo::Escuro,
            fundo: Fundos {
                painel: neutro::N875,
                recuo: neutro::N825,
                controle: neutro::N775,
                controle_hover: neutro::N675,
                flutuante: neutro::N825,
                inverso: neutro::N0,
                veu: neutro::N950.com_opacidade(45),
            },
            texto: Textos {
                forte: neutro::N0,
                medio: neutro::N300,
                fraco: neutro::N400,
                inverso: neutro::N900,
            },
            borda: Bordas {
                sutil: neutro::N700,
                forte: neutro::N450,
                amostra: neutro::N450,
            },
            selo: Selo {
                fundo: neutro::N900,
                texto: neutro::N0,
            },
            sinal: Sinais {
                erro: Cor::hex(0xFF7D8A),
                ok: Cor::hex(0x39C946),
            },
            acento: marca.acento_no_escuro.fundo,
            acento_hover: marca.acento_no_escuro.hover,
            sobre_acento: marca.acento_no_escuro.sobre,
            texto_acento: marca.texto_no_escuro,
            suave: marca.suave_no_escuro,
            chassi: marca.chassi_escuro,
        }
    }
}
