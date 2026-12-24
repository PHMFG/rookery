use candle_core::{DType, Device, Result, Tensor};
use candle_nn::{Linear, Module};

use super::weights::Pesos;

const MENOR_DIVISOR: f32 = 1e-6;

pub(super) fn linear(pesos: &Pesos, nome: &str, entra: usize, sai: usize) -> Result<Linear> {
    let peso = pesos.inteiro(&format!("{nome}.weight"), [sai, entra])?;
    Ok(Linear::new(peso, None))
}

pub(super) struct Norma {
    escala: Tensor,
}

impl Norma {
    pub fn nova(pesos: &Pesos, nome: &str, tamanho: usize) -> Result<Self> {
        let escala = pesos.inteiro(&format!("{nome}.weight"), [tamanho])?;
        Ok(Self { escala })
    }

    pub fn sem_escala(aparelho: &Device, tamanho: usize) -> Result<Self> {
        let escala = Tensor::ones(tamanho, DType::BF16, aparelho)?;
        Ok(Self { escala })
    }

    pub fn aplicar(&self, x: &Tensor) -> Result<Tensor> {
        candle_nn::ops::rms_norm(&x.contiguous()?, &self.escala, MENOR_DIVISOR)
    }
}

pub(super) struct Giro {
    cosseno: Tensor,
    seno: Tensor,
}

impl Giro {
    pub fn novo(
        base: f64,
        lado: usize,
        posicoes: impl IntoIterator<Item = u32>,
        aparelho: &Device,
    ) -> Result<Self> {
        let frequencias: Vec<f32> = (0..lado / 2)
            .map(|i| base.powf(-2.0 * i as f64 / lado as f64) as f32)
            .collect();
        let angulos: Vec<f32> = posicoes
            .into_iter()
            .flat_map(|posicao| frequencias.iter().map(move |f| posicao as f32 * f))
            .collect();
        let forma = (angulos.len() / frequencias.len(), frequencias.len());
        let angulos = Tensor::from_vec(angulos, forma, &Device::Cpu)?;
        let pronto = |x: Tensor| x.to_dtype(DType::BF16)?.to_device(aparelho);
        Ok(Self {
            cosseno: pronto(angulos.cos()?)?,
            seno: pronto(angulos.sin()?)?,
        })
    }

    pub fn aplicar(&self, x: &Tensor) -> Result<Tensor> {
        candle_nn::rotary_emb::rope(&x.contiguous()?, &self.cosseno, &self.seno)
    }
}

pub(super) struct Mistura {
    porta: Linear,
    sobe: Linear,
    desce: Linear,
}

impl Mistura {
    pub fn nova(
        pesos: &Pesos,
        [porta, sobe, desce]: [String; 3],
        largura: usize,
        meio: usize,
    ) -> Result<Self> {
        Ok(Self {
            porta: linear(pesos, &porta, largura, meio)?,
            sobe: linear(pesos, &sobe, largura, meio)?,
            desce: linear(pesos, &desce, meio, largura)?,
        })
    }

    pub fn aplicar(&self, x: &Tensor) -> Result<Tensor> {
        let porta = self.porta.forward(x)?.gelu()?;
        self.desce.forward(&(porta * self.sobe.forward(x)?)?)
    }
}

pub(super) fn separar_cabecas(x: &Tensor, cabecas: usize) -> Result<Tensor> {
    let (lote, palavras, largura) = x.dims3()?;
    x.reshape((lote, palavras, cabecas, largura / cabecas))?
        .transpose(1, 2)
}

pub(super) fn juntar_cabecas(x: &Tensor) -> Result<Tensor> {
    x.transpose(1, 2)?.contiguous()?.flatten_from(2)
}

pub(super) fn atencao(
    pergunta: &Tensor,
    chave: &Tensor,
    valor: &Tensor,
    mascara: Option<&Tensor>,
) -> Result<Tensor> {
    let mascara = mascara
        .map(|mascara| {
            let (lote, cabecas, perguntas, _) = pergunta.dims4()?;
            mascara.broadcast_as((lote, cabecas, perguntas, chave.dim(2)?))
        })
        .transpose()?;
    candle_nn::ops::sdpa(pergunta, chave, valor, mascara.as_ref(), false, 1.0, 1.0)
}

pub(super) fn atencao_larga(pergunta: &Tensor, chave: &Tensor, valor: &Tensor) -> Result<Tensor> {
    let (lote, cabecas, _, _) = pergunta.dims4()?;
    let repetido = |x: &Tensor| {
        let (_, _, palavras, lado) = x.dims4()?;
        x.broadcast_as((lote, cabecas, palavras, lado))?
            .contiguous()
    };
    let pesos = pergunta.matmul(&repetido(chave)?.transpose(2, 3)?)?;
    candle_nn::ops::softmax_last_dim(&pesos)?.matmul(&repetido(valor)?)
}
