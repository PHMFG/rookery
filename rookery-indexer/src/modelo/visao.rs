use candle_core::{DType, Device, Result, Tensor};
use candle_nn::{Linear, Module};

use super::camadas::{Giro, Mistura, Norma, atencao, juntar_cabecas, linear, separar_cabecas};
use super::pesos::Pesos;
use super::{Pausa, texto};
use crate::imagem::{Imagem, LADO_DO_QUADRO, QUADROS_POR_PEDACO};

const LARGURA: usize = 768;
const MEIO: usize = 3072;
const CAMADAS: usize = 16;
const CABECAS: usize = 12;
const LADO: usize = LARGURA / CABECAS;
const BASE: f64 = 100.0;
const POSICOES: u32 = 10_240;
const CORES: usize = 3;
const CAMADAS_POR_PAUSA: usize = 2;

struct Grade {
    colunas: Giro,
    linhas: Giro,
}

impl Grade {
    fn aplicar(&self, x: &Tensor) -> Result<Tensor> {
        let metades = x.chunk(2, 3)?;
        let [coluna, linha] = metades.as_slice() else {
            candle_core::bail!("a imagem precisa de duas metades por cabeça");
        };
        Tensor::cat(
            &[self.colunas.aplicar(coluna)?, self.linhas.aplicar(linha)?],
            3,
        )
    }
}

struct Camada {
    antes_da_atencao: Norma,
    pergunta: Linear,
    chave: Linear,
    valor: Linear,
    saida: Linear,
    norma_da_pergunta: Norma,
    norma_da_chave: Norma,
    norma_do_valor: Norma,
    depois_da_atencao: Norma,
    antes_da_mistura: Norma,
    mistura: Mistura,
    depois_da_mistura: Norma,
}

impl Camada {
    fn nova(pesos: &Pesos, camada: usize) -> Result<Self> {
        let nome = format!("vision_tower.encoder.layers.{camada}");
        let norma = |qual: &str| Norma::nova(pesos, &format!("{nome}.{qual}_layernorm"), LARGURA);
        let projecao = |qual: &str| {
            let nome = format!("{nome}.self_attn.{qual}_proj.linear");
            linear(pesos, &nome, LARGURA, LARGURA)
        };
        let mistura = ["gate", "up", "down"].map(|qual| format!("{nome}.mlp.{qual}_proj.linear"));
        Ok(Self {
            antes_da_atencao: norma("input")?,
            pergunta: projecao("q")?,
            chave: projecao("k")?,
            valor: projecao("v")?,
            saida: projecao("o")?,
            norma_da_pergunta: Norma::nova(pesos, &format!("{nome}.self_attn.q_norm"), LADO)?,
            norma_da_chave: Norma::nova(pesos, &format!("{nome}.self_attn.k_norm"), LADO)?,
            norma_do_valor: Norma::sem_escala(pesos.aparelho(), LADO)?,
            depois_da_atencao: norma("post_attention")?,
            antes_da_mistura: norma("pre_feedforward")?,
            mistura: Mistura::nova(pesos, mistura, LARGURA, MEIO)?,
            depois_da_mistura: norma("post_feedforward")?,
        })
    }

    fn atencao(&self, x: &Tensor, grade: &Grade) -> Result<Tensor> {
        let pergunta = separar_cabecas(&self.pergunta.forward(x)?, CABECAS)?;
        let chave = separar_cabecas(&self.chave.forward(x)?, CABECAS)?;
        let valor = separar_cabecas(&self.valor.forward(x)?, CABECAS)?;
        let pergunta = grade.aplicar(&self.norma_da_pergunta.aplicar(&pergunta)?)?;
        let chave = grade.aplicar(&self.norma_da_chave.aplicar(&chave)?)?;
        let valor = self.norma_do_valor.aplicar(&valor)?;
        let misturado = atencao(&pergunta, &chave, &valor, None)?;
        self.saida.forward(&juntar_cabecas(&misturado)?)
    }

    fn aplicar(&self, x: &Tensor, grade: &Grade) -> Result<Tensor> {
        let atento = self.atencao(&self.antes_da_atencao.aplicar(x)?, grade)?;
        let x = (x + self.depois_da_atencao.aplicar(&atento)?)?;
        let misturado = self.mistura.aplicar(&self.antes_da_mistura.aplicar(&x)?)?;
        &x + self.depois_da_mistura.aplicar(&misturado)?
    }
}

pub(super) struct TorreDeVisao {
    entrada: Linear,
    camadas: Vec<Camada>,
    norma: Norma,
    saida: Linear,
}

impl TorreDeVisao {
    pub fn abrir(pesos: &Pesos) -> Result<Self> {
        let ponto = LADO_DO_QUADRO as usize * LADO_DO_QUADRO as usize * CORES;
        Ok(Self {
            entrada: linear(
                pesos,
                "vision_tower.patch_embedder.input_proj",
                ponto,
                LARGURA,
            )?,
            camadas: (0..CAMADAS)
                .map(|camada| Camada::nova(pesos, camada))
                .collect::<Result<_>>()?,
            norma: Norma::sem_escala(pesos.aparelho(), LARGURA)?,
            saida: linear(
                pesos,
                "embed_vision.embedding_projection",
                LARGURA,
                texto::LARGURA,
            )?,
        })
    }

    pub fn ver(&self, pesos: &Pesos, imagem: &Imagem, pausa: Pausa) -> Result<Tensor> {
        let (colunas, linhas) = imagem.quadros();
        let aparelho = pesos.aparelho();
        let coluna = || (0..linhas).flat_map(move |_| 0..colunas);
        let linha = || (0..linhas).flat_map(move |linha| (0..colunas).map(move |_| linha));
        let grade = Grade {
            colunas: Giro::novo(BASE, LADO / 2, coluna(), aparelho)?,
            linhas: Giro::novo(BASE, LADO / 2, linha(), aparelho)?,
        };
        let lugar =
            (lugares(pesos, 0, colunas, coluna())? + lugares(pesos, POSICOES, linhas, linha())?)?;
        let mut x = (self.entrada.forward(&quadros(imagem, aparelho)?)? + lugar)?.unsqueeze(0)?;
        for (feitas, camada) in self.camadas.iter().enumerate() {
            if feitas > 0 && feitas.is_multiple_of(CAMADAS_POR_PAUSA) {
                pausa()?;
            }
            x = camada.aplicar(&x, &grade)?;
        }
        let pedacos = juntar_quadros(&x.squeeze(0)?, colunas as usize, linhas as usize)?;
        self.saida.forward(&self.norma.aplicar(&pedacos)?)
    }
}

fn lugares(
    pesos: &Pesos,
    primeira: u32,
    quantas: u32,
    ordem: impl Iterator<Item = u32>,
) -> Result<Tensor> {
    let tabela = pesos.linhas(
        "vision_tower.patch_embedder.position_embedding_table",
        primeira..primeira + quantas,
    )?;
    let ordem: Vec<u32> = ordem.collect();
    let total = ordem.len();
    tabela.index_select(&Tensor::from_vec(ordem, total, pesos.aparelho())?, 0)
}

fn quadros(imagem: &Imagem, aparelho: &Device) -> Result<Tensor> {
    let (colunas, linhas) = imagem.quadros();
    let (colunas, linhas) = (colunas as usize, linhas as usize);
    let lado = LADO_DO_QUADRO as usize;
    let pontos: Vec<f32> = imagem
        .cores()
        .iter()
        .map(|cor| f32::from(*cor) / 127.5 - 1.0)
        .collect();
    Tensor::from_vec(pontos, &[linhas, lado, colunas, lado * CORES], &Device::Cpu)?
        .transpose(1, 2)?
        .contiguous()?
        .reshape((linhas * colunas, lado * lado * CORES))?
        .to_dtype(DType::BF16)?
        .to_device(aparelho)
}

fn juntar_quadros(x: &Tensor, colunas: usize, linhas: usize) -> Result<Tensor> {
    let lado = QUADROS_POR_PEDACO as usize;
    let x = x
        .to_dtype(DType::F32)?
        .reshape((linhas / lado, lado, colunas / lado, lado, LARGURA))?
        .mean((1, 3))?
        .reshape((linhas * colunas / (lado * lado), LARGURA))?;
    (x * (LARGURA as f64).sqrt())?.to_dtype(DType::BF16)
}
