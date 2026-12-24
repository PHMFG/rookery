#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curva {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

pub mod tempo {
    use std::time::Duration;

    pub const BATIDA: Duration = Duration::from_micros(33_333);
    pub const TEXTO: Duration = Duration::from_millis(200);
    pub const RESPOSTA: Duration = Duration::from_millis(333);
    pub const DESLIZE: Duration = Duration::from_millis(400);
    pub const TROCA: Duration = Duration::from_millis(467);
    pub const AVISO: Duration = Duration::from_millis(467);
    pub const CONTEUDO: Duration = Duration::from_millis(833);
    pub const TRAVESSIA: Duration = Duration::from_millis(1200);
    pub const MARCA: Duration = Duration::from_millis(2133);
    pub const ESPERA: Duration = Duration::from_millis(2800);
}

pub mod curva {
    use super::Curva;

    pub const S: Curva = nova(0.5, 0.0, 0.35, 1.0);
    pub const FREADA: Curva = nova(0.2, 0.7, 0.3, 1.0);
    pub const ARRANCADA: Curva = nova(0.8, 0.0, 0.9, 0.2);
    pub const MOLA: Curva = nova(0.3, 0.3, 0.3, 1.4);
    pub const MOLA_CURTA: Curva = nova(0.3, 0.3, 0.3, 1.2);

    const fn nova(x1: f32, y1: f32, x2: f32, y2: f32) -> Curva {
        Curva { x1, y1, x2, y2 }
    }
}
