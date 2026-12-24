use std::collections::HashMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

use candle_core::{DType, Device, Error, Result, Tensor};
use serde::Deserialize;
use serde_json::Value;

const BYTES_DO_TAMANHO: usize = 8;
const MAIOR_CABECALHO: usize = 16 * 1024 * 1024;
const SEM_PESO: &str = "__metadata__";

#[derive(Deserialize)]
struct Ficha {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: (usize, usize),
}

pub(super) struct Pesos {
    arquivo: File,
    inicio: usize,
    fichas: HashMap<String, Ficha>,
    aparelho: Device,
}

impl Pesos {
    pub fn abrir(caminho: &Path, aparelho: Device) -> Result<Self> {
        let arquivo = File::open(caminho)?;
        let mut tamanho = [0; BYTES_DO_TAMANHO];
        arquivo.read_exact_at(&mut tamanho, 0)?;
        let tamanho = usize::try_from(u64::from_le_bytes(tamanho))
            .ok()
            .filter(|tamanho| *tamanho <= MAIOR_CABECALHO)
            .ok_or_else(|| Error::Msg("o arquivo do modelo está danificado".into()))?;
        let mut cabecalho = vec![0; tamanho];
        arquivo.read_exact_at(&mut cabecalho, BYTES_DO_TAMANHO as u64)?;
        Ok(Self {
            arquivo,
            inicio: BYTES_DO_TAMANHO + tamanho,
            fichas: fichas(&cabecalho).map_err(Error::wrap)?,
            aparelho,
        })
    }

    pub const fn aparelho(&self) -> &Device {
        &self.aparelho
    }

    pub fn inteiro<const N: usize>(&self, nome: &str, forma: [usize; N]) -> Result<Tensor> {
        let ficha = self.ficha(nome)?;
        if ficha.shape != forma {
            return Err(Error::Msg(format!(
                "{nome} tem a forma {:?}, e o esperado era {forma:?}",
                ficha.shape
            )));
        }
        let (de, ate) = ficha.data_offsets;
        let mut dados = vec![0; ate.saturating_sub(de)];
        self.copiar(&mut dados, de)?;
        Tensor::from_raw_buffer(&dados, DType::BF16, &forma, &self.aparelho)
    }

    pub fn linhas(&self, nome: &str, quais: impl IntoIterator<Item = u32>) -> Result<Tensor> {
        let ficha = self.ficha(nome)?;
        let largura = ficha.shape.last().copied().unwrap_or_default();
        let bytes = largura * DType::BF16.size_in_bytes();
        let (de, ate) = ficha.data_offsets;
        let mut dados = Vec::new();
        for linha in quais {
            let comeco = de + linha as usize * bytes;
            if comeco + bytes > ate {
                return Err(Error::Msg(format!("{nome} não tem a linha {linha}")));
            }
            let escritos = dados.len();
            dados.resize(escritos + bytes, 0);
            self.copiar(&mut dados[escritos..], comeco)?;
        }
        let forma = [dados.len() / bytes.max(1), largura];
        Tensor::from_raw_buffer(&dados, DType::BF16, &forma, &self.aparelho)
    }

    fn copiar(&self, dados: &mut [u8], de: usize) -> Result<()> {
        Ok(self
            .arquivo
            .read_exact_at(dados, (self.inicio + de) as u64)?)
    }

    fn ficha(&self, nome: &str) -> Result<&Ficha> {
        self.fichas
            .get(nome)
            .filter(|ficha| ficha.dtype == "BF16")
            .ok_or_else(|| Error::Msg(format!("o modelo não tem {nome} em bf16")))
    }
}

fn fichas(cabecalho: &[u8]) -> serde_json::Result<HashMap<String, Ficha>> {
    let mut lidas: HashMap<String, Value> = serde_json::from_slice(cabecalho)?;
    lidas.remove(SEM_PESO);
    lidas
        .into_iter()
        .map(|(nome, ficha)| Ok((nome, serde_json::from_value(ficha)?)))
        .collect()
}
