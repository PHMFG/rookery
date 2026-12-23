Os nomes e os tipos de `rookery::tokens`, tirados do código. O guia `tokens.md` explica como usar.

Em um `trait`, a função com `{ .. }` já vem pronta, e o app só a escreve se quiser outra resposta. Em um `struct`, `..` diz que há campos que o app não alcança.

```rust,ignore
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acento {
    pub fundo: Cor,
    pub hover: Cor,
    pub sobre: Cor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bordas {
    pub sutil: Cor,
    pub forte: Cor,
    pub amostra: Cor,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cor { .. }
impl Cor {
    pub fn contraste(self, outra: Self) -> f64;
    pub const fn hex(rgb: u32) -> Self;
    pub const fn com_opacidade(self, porcento: u8) -> Self;
    pub const fn rgba(self) -> u32;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curva {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estilo {
    pub tamanho: f32,
    pub peso: u16,
    pub linha: f32,
    pub entre_letras: f32,
}

pub const FAMILIA: &str = "Sora";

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Claro,
    Escuro,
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
    pub const fn novo(marca: &Marca, modo: Modo) -> Self;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Textos {
    pub forte: Cor,
    pub medio: Cor,
    pub fraco: Cor,
    pub inverso: Cor,
}

pub mod altura {
    pub const CHIP: f32 = 20.0;
    pub const CONTROLE: f32 = 28.0;
    pub const CONTROLE_GRANDE: f32 = 36.0;
    pub const ICONE: f32 = 20.0;
}

pub mod celula {
    pub const MOVIMENTO: f32 = 4.0;
    pub const ICONE: f32 = 2.0;
}

pub mod curva {
    pub const S: Curva = nova(0.5, 0.0, 0.35, 1.0);
    pub const FREADA: Curva = nova(0.2, 0.7, 0.3, 1.0);
    pub const ARRANCADA: Curva = nova(0.8, 0.0, 0.9, 0.2);
    pub const MOLA: Curva = nova(0.3, 0.3, 0.3, 1.4);
    pub const MOLA_CURTA: Curva = nova(0.3, 0.3, 0.3, 1.2);
}

pub mod espaco {
    pub const E2: f32 = 2.0;
    pub const E4: f32 = 4.0;
    pub const E8: f32 = 8.0;
    pub const E12: f32 = 12.0;
    pub const E16: f32 = 16.0;
    pub const E24: f32 = 24.0;
    pub const E32: f32 = 32.0;
}

pub mod frente {
    pub const PEQUENA: f32 = 4.0;
    pub const MEDIA: f32 = 8.0;
    pub const JANELA: f32 = 16.0;
}

pub mod neutro {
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

pub mod raio {
    pub const CELULA: f32 = 4.0;
    pub const CONTROLE: f32 = 8.0;
    pub const FLUTUANTE: f32 = 12.0;
    pub const PAINEL: f32 = 16.0;
    pub const JANELA: f32 = 24.0;
}

pub mod tempo {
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

pub mod texto {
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
}

pub mod traco {
    pub const FINO: f32 = 1.0;
    pub const MARCA: f32 = 2.0;
}
```
