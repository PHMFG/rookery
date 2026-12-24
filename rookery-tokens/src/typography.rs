pub const FAMILIA: &str = "Sora";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estilo {
    pub tamanho: f32,
    pub peso: u16,
    pub linha: f32,
    pub entre_letras: f32,
}

pub mod texto {
    use super::Estilo;

    pub const MARCA_GRANDE: Estilo = novo(128.0, 400, 1.0, -10.24);
    pub const MARCA_MEDIA: Estilo = novo(48.0, 400, 1.05, -3.84);
    pub const MARCA_PEQUENA: Estilo = novo(18.0, 400, 1.1, -1.44);
    pub const TITULO_GRANDE: Estilo = novo(32.0, 400, 1.2, -1.6);
    pub const TITULO_MEDIO: Estilo = novo(20.0, 400, 1.3, -0.8);
    pub const TITULO_PEQUENO: Estilo = novo(15.0, 600, 1.333, -0.3);
    pub const CORPO_GRANDE: Estilo = novo(15.0, 400, 1.6, -0.15);
    pub const CORPO_MEDIO: Estilo = novo(13.0, 400, 1.385, -0.13);
    pub const ROTULO_MEDIO: Estilo = novo(13.0, 600, 1.385, -0.13);
    pub const ROTULO_PEQUENO: Estilo = novo(12.0, 400, 1.333, 0.0);

    const fn novo(tamanho: f32, peso: u16, linha: f32, entre_letras: f32) -> Estilo {
        Estilo {
            tamanho,
            peso,
            linha,
            entre_letras,
        }
    }
}
