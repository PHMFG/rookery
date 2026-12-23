use image::{Rgba, RgbaImage};

use crate::matriz::{Matriz, produto, unitario};

const VOLTA: f32 = -0.6;
const INCLINACAO: f32 = 0.35;
const FOLGA: f32 = 0.94;
const PONTOS_POR_PIXEL: u32 = 2;
const LUZ_DE_FUNDO: f32 = 0.6;
const LUZ_PRINCIPAL: f32 = 0.7;
const DE_ONDE_VEM_A_LUZ: [f32; 3] = [-0.4, 0.65, 0.65];
const CINZA: [f32; 3] = [0.6; 3];
const OPACO: f32 = 0.5;

pub(crate) struct Vertice {
    pub lugar: [f32; 3],
    pub normal: Option<[f32; 3]>,
    pub textura: [f32; 2],
    pub cor: [f32; 3],
}

pub(crate) struct Triangulo {
    pub cantos: [usize; 3],
    pub acabamento: Option<usize>,
}

pub(crate) struct Acabamento {
    pub cor: [f32; 4],
    pub textura: Option<RgbaImage>,
}

pub(crate) struct Malha {
    pub vertices: Vec<Vertice>,
    pub triangulos: Vec<Triangulo>,
    pub acabamentos: Vec<Acabamento>,
}

impl Malha {
    pub fn desenhar(&self, lado: u32) -> Option<RgbaImage> {
        let camera = Matriz::camera(VOLTA, INCLINACAO);
        let vistos: Vec<[f32; 3]> = self
            .vertices
            .iter()
            .map(|vertice| camera.ponto(vertice.lugar))
            .collect();
        let quadro = Quadro::em_volta(self, &vistos, lado * PONTOS_POR_PIXEL)?;
        let mut tela = Tela::nova(quadro.largura, quadro.altura);
        for triangulo in &self.triangulos {
            self.pintar(triangulo, &vistos, camera, &quadro, &mut tela);
        }
        Some(tela.reduzir())
    }

    fn pintar(
        &self,
        triangulo: &Triangulo,
        vistos: &[[f32; 3]],
        camera: Matriz,
        quadro: &Quadro,
        tela: &mut Tela,
    ) {
        let pontos = triangulo.cantos.map(|canto| quadro.na_tela(vistos[canto]));
        let [a, b, c] = pontos;
        let area = lado_da_borda(a, b, c);
        let Some(face) = unitario(produto(
            menos(vistos[triangulo.cantos[1]], vistos[triangulo.cantos[0]]),
            menos(vistos[triangulo.cantos[2]], vistos[triangulo.cantos[0]]),
        )) else {
            return;
        };
        if area == 0.0 || !area.is_finite() {
            return;
        }
        let normais = triangulo.cantos.map(|canto| {
            self.vertices[canto]
                .normal
                .map_or(face, |normal| camera.direcao(normal))
        });
        let acabamento = triangulo
            .acabamento
            .and_then(|numero| self.acabamentos.get(numero));
        let (colunas, linhas) = tela.dentro(pontos);
        for y in linhas {
            for x in colunas.clone() {
                let aqui = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
                let pesos = [
                    lado_da_borda(b, c, aqui) / area,
                    lado_da_borda(c, a, aqui) / area,
                    lado_da_borda(a, b, aqui) / area,
                ];
                if pesos.iter().any(|peso| *peso < 0.0) {
                    continue;
                }
                let perto = misturar(pesos, pontos.map(|[_, _, z]| [z]))[0];
                if perto <= tela.perto(x, y) {
                    continue;
                }
                let vertices = triangulo.cantos.map(|canto| &self.vertices[canto]);
                let Some(cor) = cor_da_peca(acabamento, pesos, vertices) else {
                    continue;
                };
                tela.por(x, y, perto, iluminar(cor, misturar(pesos, normais)));
            }
        }
    }
}

struct Quadro {
    canto: [f32; 2],
    escala: f32,
    largura: u32,
    altura: u32,
}

impl Quadro {
    fn em_volta(malha: &Malha, vistos: &[[f32; 3]], lado: u32) -> Option<Self> {
        let (mut menor, mut maior) = ([f32::MAX; 2], [f32::MIN; 2]);
        for canto in malha
            .triangulos
            .iter()
            .flat_map(|triangulo| triangulo.cantos)
        {
            for eixo in 0..2 {
                menor[eixo] = menor[eixo].min(vistos[canto][eixo]);
                maior[eixo] = maior[eixo].max(vistos[canto][eixo]);
            }
        }
        let tamanho = [maior[0] - menor[0], maior[1] - menor[1]];
        let comprido = tamanho[0].max(tamanho[1]);
        if !comprido.is_finite() || comprido <= 0.0 {
            return None;
        }
        let escala = lado as f32 * FOLGA / comprido;
        let sobra = lado as f32 * (1.0 - FOLGA);
        let em_pontos = |medida: f32| ((medida * escala + sobra) as u32).clamp(1, lado);
        let (largura, altura) = (em_pontos(tamanho[0]), em_pontos(tamanho[1]));
        Some(Self {
            canto: [
                menor[0] - (largura as f32 / escala - tamanho[0]) / 2.0,
                maior[1] + (altura as f32 / escala - tamanho[1]) / 2.0,
            ],
            escala,
            largura,
            altura,
        })
    }

    fn na_tela(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [
            (x - self.canto[0]) * self.escala,
            (self.canto[1] - y) * self.escala,
            z,
        ]
    }
}

struct Tela {
    largura: u32,
    altura: u32,
    cores: Vec<[u8; 3]>,
    fundos: Vec<f32>,
}

impl Tela {
    fn nova(largura: u32, altura: u32) -> Self {
        let pontos = largura as usize * altura as usize;
        Self {
            largura,
            altura,
            cores: vec![[0; 3]; pontos],
            fundos: vec![f32::NEG_INFINITY; pontos],
        }
    }

    fn dentro(&self, pontos: [[f32; 3]; 3]) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
        let faixa = |eixo: usize, fim: u32| {
            let valores = pontos.map(|ponto| ponto[eixo]);
            let menor = valores.into_iter().fold(f32::MAX, f32::min).max(0.0);
            let maior = valores.into_iter().fold(0.0, f32::max);
            menor as u32..(maior.ceil() as u32).min(fim)
        };
        (faixa(0, self.largura), faixa(1, self.altura))
    }

    const fn posicao(&self, x: u32, y: u32) -> usize {
        y as usize * self.largura as usize + x as usize
    }

    fn perto(&self, x: u32, y: u32) -> f32 {
        self.fundos[self.posicao(x, y)]
    }

    fn por(&mut self, x: u32, y: u32, perto: f32, cor: [u8; 3]) {
        let posicao = self.posicao(x, y);
        self.fundos[posicao] = perto;
        self.cores[posicao] = cor;
    }

    fn reduzir(&self) -> RgbaImage {
        let lado = PONTOS_POR_PIXEL;
        let (largura, altura) = ((self.largura / lado).max(1), (self.altura / lado).max(1));
        RgbaImage::from_fn(largura, altura, |x, y| {
            let (mut soma, mut cheios) = ([0_u32; 3], 0);
            for (dx, dy) in (0..lado).flat_map(|dx| (0..lado).map(move |dy| (dx, dy))) {
                let (x, y) = (x * lado + dx, y * lado + dy);
                if x >= self.largura || y >= self.altura || self.perto(x, y).is_infinite() {
                    continue;
                }
                let cor = self.cores[self.posicao(x, y)];
                for (canal, valor) in soma.iter_mut().zip(cor) {
                    *canal += u32::from(valor);
                }
                cheios += 1;
            }
            let [vermelho, verde, azul] = soma.map(|canal| (canal / cheios.max(1)) as u8);
            let opacidade = (cheios * u32::from(u8::MAX) / (lado * lado)) as u8;
            Rgba([vermelho, verde, azul, opacidade])
        })
    }
}

fn cor_da_peca(
    acabamento: Option<&Acabamento>,
    pesos: [f32; 3],
    vertices: [&Vertice; 3],
) -> Option<[f32; 3]> {
    let do_vertice = misturar(pesos, vertices.map(|vertice| vertice.cor));
    let Some(acabamento) = acabamento else {
        return Some(vezes(do_vertice, CINZA));
    };
    let [vermelho, verde, azul, mut opacidade] = acabamento.cor;
    let mut cor = vezes(do_vertice, [vermelho, verde, azul]);
    if let Some(textura) = &acabamento.textura {
        let ponto = misturar(pesos, vertices.map(|vertice| vertice.textura));
        let [r, g, b, a] = ponto_da_textura(textura, ponto);
        cor = vezes(cor, [r, g, b].map(|canal| linear(f32::from(canal) / 255.0)));
        opacidade *= f32::from(a) / 255.0;
    }
    (opacidade >= OPACO).then_some(cor)
}

fn ponto_da_textura(textura: &RgbaImage, [u, v]: [f32; 2]) -> [u8; 4] {
    let dentro = |valor: f32, fim: u32| {
        let valor = if valor.is_finite() {
            valor.rem_euclid(1.0)
        } else {
            0.0
        };
        ((valor * fim as f32) as u32).min(fim - 1)
    };
    textura
        .get_pixel(dentro(u, textura.width()), dentro(v, textura.height()))
        .0
}

fn iluminar(cor: [f32; 3], normal: [f32; 3]) -> [u8; 3] {
    let normal = unitario(normal).unwrap_or([0.0, 0.0, 1.0]);
    let virada = if normal[2] < 0.0 {
        normal.map(|valor| -valor)
    } else {
        normal
    };
    let luz = unitario(DE_ONDE_VEM_A_LUZ).unwrap_or([0.0, 0.0, 1.0]);
    let de_frente: f32 = virada.iter().zip(luz).map(|(a, b)| a * b).sum();
    let claro = LUZ_DE_FUNDO + LUZ_PRINCIPAL * de_frente.max(0.0);
    cor.map(|canal| (para_a_tela(canal * claro) * 255.0).round() as u8)
}

fn linear(valor: f32) -> f32 {
    if valor <= 0.040_45 {
        valor / 12.92
    } else {
        ((valor + 0.055) / 1.055).powf(2.4)
    }
}

fn para_a_tela(valor: f32) -> f32 {
    let valor = valor.clamp(0.0, 1.0);
    if valor <= 0.003_130_8 {
        valor * 12.92
    } else {
        1.055 * valor.powf(1.0 / 2.4) - 0.055
    }
}

fn misturar<const N: usize>(pesos: [f32; 3], valores: [[f32; N]; 3]) -> [f32; N] {
    let mut soma = [0.0; N];
    for (peso, valor) in pesos.into_iter().zip(valores) {
        for (total, parte) in soma.iter_mut().zip(valor) {
            *total += peso * parte;
        }
    }
    soma
}

fn vezes(uma: [f32; 3], outra: [f32; 3]) -> [f32; 3] {
    [uma[0] * outra[0], uma[1] * outra[1], uma[2] * outra[2]]
}

fn menos(um: [f32; 3], outro: [f32; 3]) -> [f32; 3] {
    [um[0] - outro[0], um[1] - outro[1], um[2] - outro[2]]
}

fn lado_da_borda(a: [f32; 3], b: [f32; 3], ponto: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (ponto[1] - a[1]) - (b[1] - a[1]) * (ponto[0] - a[0])
}
