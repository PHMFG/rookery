#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cor {
    vermelho: u8,
    verde: u8,
    azul: u8,
    opacidade: u8,
}

impl Cor {
    pub const fn hex(rgb: u32) -> Self {
        let [_, vermelho, verde, azul] = rgb.to_be_bytes();
        Self {
            vermelho,
            verde,
            azul,
            opacidade: u8::MAX,
        }
    }

    pub const fn com_opacidade(self, porcento: u8) -> Self {
        let porcento = if porcento > 100 { 100 } else { porcento };
        let opacidade = ((porcento as u16 * 255 + 50) / 100) as u8;
        Self { opacidade, ..self }
    }

    pub const fn rgba(self) -> u32 {
        u32::from_be_bytes([self.vermelho, self.verde, self.azul, self.opacidade])
    }

    pub fn contraste(self, outra: Self) -> f64 {
        let (a, b) = (self.luminancia(), outra.luminancia());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn luminancia(self) -> f64 {
        0.2126 * linear(self.vermelho) + 0.7152 * linear(self.verde) + 0.0722 * linear(self.azul)
    }
}

fn linear(canal: u8) -> f64 {
    let canal = f64::from(canal) / 255.0;
    if canal <= 0.04045 {
        canal / 12.92
    } else {
        ((canal + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn opacidade_vai_no_ultimo_byte() {
        assert_eq!(Cor::hex(0x0A0A0A).com_opacidade(45).rgba(), 0x0A0A_0A73);
        assert_eq!(Cor::hex(0xFFFFFF).com_opacidade(200).rgba(), 0xFFFF_FFFF);
    }

    #[test]
    fn contraste_de_preto_com_branco_e_21() {
        let contraste = Cor::hex(0x000000).contraste(Cor::hex(0xFFFFFF));
        assert!((contraste - 21.0).abs() < 0.001);
    }
}
