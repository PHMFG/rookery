use std::sync::Arc;

use candle_core::{D, DType, Device, Result, Tensor};
use candle_nn::{Linear, Module};

use super::Pausa;
use super::layers::{
    Giro, Mistura, Norma, atencao, atencao_larga, juntar_cabecas, linear, separar_cabecas,
};
use super::weights::Pesos;

pub(super) const LARGURA: usize = 512;
pub(super) const MAIOR_TEXTO: usize = 2048;
const NUMEROS: usize = 768;
const MEIO: usize = 2048;
const CAMADAS: usize = 24;
const CABECAS: usize = 4;
const ALCANCE: usize = 512;
const CAMADAS_POR_PAUSA: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visao {
    Perto,
    Tudo,
}

impl Visao {
    const fn da_camada(camada: usize) -> Self {
        if camada % 6 == 5 {
            Self::Tudo
        } else {
            Self::Perto
        }
    }

    const fn lado(self) -> usize {
        match self {
            Self::Perto => 256,
            Self::Tudo => 512,
        }
    }

    const fn cabecas_de_chave(self) -> usize {
        match self {
            Self::Perto => 2,
            Self::Tudo => 1,
        }
    }

    const fn base(self) -> f64 {
        match self {
            Self::Perto => 1e4,
            Self::Tudo => 1e6,
        }
    }

    fn giro(self, aparelho: &Device) -> Result<Arc<Giro>> {
        let posicoes = 0..MAIOR_TEXTO as u32;
        Giro::novo(self.base(), self.lado(), posicoes, aparelho).map(Arc::new)
    }
}

struct Atencao {
    pergunta: Linear,
    chave: Linear,
    valor: Linear,
    saida: Linear,
    norma_da_pergunta: Norma,
    norma_da_chave: Norma,
    norma_do_valor: Norma,
    giro: Arc<Giro>,
    visao: Visao,
}

impl Atencao {
    fn nova(pesos: &Pesos, nome: &str, visao: Visao, giro: Arc<Giro>) -> Result<Self> {
        let lado = visao.lado();
        let perguntas = CABECAS * lado;
        let chaves = visao.cabecas_de_chave() * lado;
        Ok(Self {
            pergunta: linear(pesos, &format!("{nome}.q_proj"), LARGURA, perguntas)?,
            chave: linear(pesos, &format!("{nome}.k_proj"), LARGURA, chaves)?,
            valor: linear(pesos, &format!("{nome}.v_proj"), LARGURA, chaves)?,
            saida: linear(pesos, &format!("{nome}.o_proj"), perguntas, LARGURA)?,
            norma_da_pergunta: Norma::nova(pesos, &format!("{nome}.q_norm"), lado)?,
            norma_da_chave: Norma::nova(pesos, &format!("{nome}.k_norm"), lado)?,
            norma_do_valor: Norma::sem_escala(pesos.aparelho(), lado)?,
            giro,
            visao,
        })
    }

    fn aplicar(&self, x: &Tensor, mascara: Option<&Tensor>) -> Result<Tensor> {
        let chaves = self.visao.cabecas_de_chave();
        let pergunta = separar_cabecas(&self.pergunta.forward(x)?, CABECAS)?;
        let chave = separar_cabecas(&self.chave.forward(x)?, chaves)?;
        let valor = separar_cabecas(&self.valor.forward(x)?, chaves)?;
        let pergunta = self
            .giro
            .aplicar(&self.norma_da_pergunta.aplicar(&pergunta)?)?;
        let chave = self.giro.aplicar(&self.norma_da_chave.aplicar(&chave)?)?;
        let valor = self.norma_do_valor.aplicar(&valor)?;
        let mascara = mascara.filter(|_| self.visao == Visao::Perto);
        let misturado = match self.visao {
            Visao::Perto => atencao(&pergunta, &chave, &valor, mascara)?,
            Visao::Tudo => atencao_larga(&pergunta, &chave, &valor)?,
        };
        self.saida.forward(&juntar_cabecas(&misturado)?)
    }
}

struct Lembrete {
    porta: Linear,
    projecao: Linear,
    norma: Norma,
}

impl Lembrete {
    fn novo(pesos: &Pesos, nome: &str) -> Result<Self> {
        Ok(Self {
            porta: linear(
                pesos,
                &format!("{nome}.per_layer_input_gate"),
                LARGURA,
                LARGURA,
            )?,
            projecao: linear(
                pesos,
                &format!("{nome}.per_layer_projection"),
                LARGURA,
                LARGURA,
            )?,
            norma: Norma::nova(pesos, &format!("{nome}.post_per_layer_input_norm"), LARGURA)?,
        })
    }

    fn aplicar(&self, x: &Tensor, sinal: &Tensor) -> Result<Tensor> {
        let porta = (self.porta.forward(x)?.gelu()? * sinal)?;
        x + self.norma.aplicar(&self.projecao.forward(&porta)?)?
    }
}

struct Camada {
    antes_da_atencao: Norma,
    atencao: Atencao,
    depois_da_atencao: Norma,
    antes_da_mistura: Norma,
    mistura: Mistura,
    depois_da_mistura: Norma,
    lembrete: Lembrete,
    escala: Tensor,
}

impl Camada {
    fn nova(pesos: &Pesos, camada: usize, giro: Arc<Giro>) -> Result<Self> {
        let nome = format!("language_model.layers.{camada}");
        let norma = |qual: &str| Norma::nova(pesos, &format!("{nome}.{qual}_layernorm"), LARGURA);
        let mistura = ["gate", "up", "down"].map(|qual| format!("{nome}.mlp.{qual}_proj"));
        Ok(Self {
            antes_da_atencao: norma("input")?,
            atencao: Atencao::nova(
                pesos,
                &format!("{nome}.self_attn"),
                Visao::da_camada(camada),
                giro,
            )?,
            depois_da_atencao: norma("post_attention")?,
            antes_da_mistura: norma("pre_feedforward")?,
            mistura: Mistura::nova(pesos, mistura, LARGURA, MEIO)?,
            depois_da_mistura: norma("post_feedforward")?,
            lembrete: Lembrete::novo(pesos, &format!("{nome}.ple_block"))?,
            escala: pesos.inteiro(&format!("{nome}.layer_scalar"), [1])?,
        })
    }

    fn aplicar(&self, x: &Tensor, sinal: &Tensor, mascara: Option<&Tensor>) -> Result<Tensor> {
        let atento = self
            .atencao
            .aplicar(&self.antes_da_atencao.aplicar(x)?, mascara)?;
        let x = (x + self.depois_da_atencao.aplicar(&atento)?)?;
        let misturado = self.mistura.aplicar(&self.antes_da_mistura.aplicar(&x)?)?;
        let x = (&x + self.depois_da_mistura.aplicar(&misturado)?)?;
        self.lembrete
            .aplicar(&x, sinal)?
            .broadcast_mul(&self.escala)
    }
}

pub(super) struct TorreDeTexto {
    camadas: Vec<Camada>,
    sinais: Vec<Linear>,
    norma_dos_sinais: Norma,
    norma: Norma,
    saida: Linear,
}

impl TorreDeTexto {
    pub fn abrir(pesos: &Pesos) -> Result<Self> {
        let perto = Visao::Perto.giro(pesos.aparelho())?;
        let tudo = Visao::Tudo.giro(pesos.aparelho())?;
        let camadas = (0..CAMADAS)
            .map(|camada| {
                let giro = match Visao::da_camada(camada) {
                    Visao::Perto => &perto,
                    Visao::Tudo => &tudo,
                };
                Camada::nova(pesos, camada, Arc::clone(giro))
            })
            .collect::<Result<_>>()?;
        let sinal = pesos.inteiro(
            "language_model.ple.per_layer_model_projection.weight",
            [CAMADAS * LARGURA, LARGURA],
        )?;
        Ok(Self {
            camadas,
            sinais: sinal
                .chunk(CAMADAS, 0)?
                .into_iter()
                .map(|parte| Linear::new(parte, None))
                .collect(),
            norma_dos_sinais: Norma::nova(
                pesos,
                "language_model.ple.per_layer_projection_norm",
                LARGURA,
            )?,
            norma: Norma::nova(pesos, "language_model.norm", LARGURA)?,
            saida: linear(
                pesos,
                "language_model.embedding_projection",
                LARGURA,
                NUMEROS,
            )?,
        })
    }

    pub fn palavras(pesos: &Pesos, palavras: &[u32]) -> Result<Tensor> {
        let linhas = pesos.linhas(
            "language_model.embed_tokens.weight",
            palavras.iter().copied(),
        )?;
        linhas * (LARGURA as f64).sqrt()
    }

    pub fn resumir(&self, entrada: &Tensor, pausa: Pausa) -> Result<Vec<f32>> {
        let entrada = entrada.unsqueeze(0)?;
        let mascara = mascara_de_perto(entrada.dim(1)?, entrada.device())?;
        let mut x = entrada.clone();
        for (feitas, (camada, sinal)) in self.camadas.iter().zip(&self.sinais).enumerate() {
            if feitas > 0 && feitas.is_multiple_of(CAMADAS_POR_PAUSA) {
                pausa()?;
            }
            let sinal = (sinal.forward(&entrada)? / (LARGURA as f64).sqrt())?;
            let sinal = self.norma_dos_sinais.aplicar(&sinal)?;
            x = camada.aplicar(&x, &sinal, mascara.as_ref())?;
        }
        self.saida
            .forward(&self.norma.aplicar(&x)?)?
            .to_dtype(DType::F32)?
            .mean(D::Minus2)?
            .squeeze(0)?
            .to_vec1()
    }
}

fn mascara_de_perto(palavras: usize, aparelho: &Device) -> Result<Option<Tensor>> {
    if palavras <= ALCANCE + 1 {
        return Ok(None);
    }
    let mascara: Vec<f32> = (0..palavras)
        .flat_map(|de| {
            (0..palavras).map(move |para| {
                if de.abs_diff(para) <= ALCANCE {
                    0.0
                } else {
                    f32::NEG_INFINITY
                }
            })
        })
        .collect();
    Tensor::from_vec(mascara, (1, 1, palavras, palavras), &Device::Cpu)?
        .to_dtype(DType::BF16)?
        .to_device(aparelho)
        .map(Some)
}
