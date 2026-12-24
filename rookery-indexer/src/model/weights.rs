use std::collections::HashMap;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;

use candle_core::{DType, Device, Error, Result, Tensor};
use serde::Deserialize;
use serde_json::Value;

const LENGTH_BYTES: usize = 8;
const MAX_HEADER: usize = 16 * 1024 * 1024;
const METADATA_KEY: &str = "__metadata__";

#[derive(Deserialize)]
struct TensorInfo {
    dtype: String,
    shape: Vec<usize>,
    data_offsets: (usize, usize),
}

pub(super) struct Weights {
    file: File,
    data_start: usize,
    tensor_infos: HashMap<String, TensorInfo>,
    device: Device,
}

impl Weights {
    pub fn open(path: &Path, device: Device) -> Result<Self> {
        let file = File::open(path)?;
        let mut size = [0; LENGTH_BYTES];
        file.read_exact_at(&mut size, 0)?;
        let size = usize::try_from(u64::from_le_bytes(size))
            .ok()
            .filter(|size| *size <= MAX_HEADER)
            .ok_or_else(|| Error::Msg("o arquivo do modelo está danificado".into()))?;
        let mut header = vec![0; size];
        file.read_exact_at(&mut header, LENGTH_BYTES as u64)?;
        Ok(Self {
            file,
            data_start: LENGTH_BYTES + size,
            tensor_infos: tensor_infos(&header).map_err(Error::wrap)?,
            device,
        })
    }

    pub const fn device(&self) -> &Device {
        &self.device
    }

    pub fn tensor<const N: usize>(&self, name: &str, shape: [usize; N]) -> Result<Tensor> {
        let tensor_info = self.tensor_info(name)?;
        if tensor_info.shape != shape {
            return Err(Error::Msg(format!(
                "{name} tem a forma {:?}, e o esperado era {shape:?}",
                tensor_info.shape
            )));
        }
        let (start, end) = tensor_info.data_offsets;
        let mut data = vec![0; end.saturating_sub(start)];
        self.copy_into(&mut data, start)?;
        Tensor::from_raw_buffer(&data, DType::BF16, &shape, &self.device)
    }

    pub fn rows(&self, name: &str, which_rows: impl IntoIterator<Item = u32>) -> Result<Tensor> {
        let tensor_info = self.tensor_info(name)?;
        let width = tensor_info.shape.last().copied().unwrap_or_default();
        let bytes = width * DType::BF16.size_in_bytes();
        let (start, end) = tensor_info.data_offsets;
        let mut data = Vec::new();
        for row in which_rows {
            let offset = start + row as usize * bytes;
            if offset + bytes > end {
                return Err(Error::Msg(format!("{name} não tem a linha {row}")));
            }
            let filled = data.len();
            data.resize(filled + bytes, 0);
            self.copy_into(&mut data[filled..], offset)?;
        }
        let shape = [data.len() / bytes.max(1), width];
        Tensor::from_raw_buffer(&data, DType::BF16, &shape, &self.device)
    }

    fn copy_into(&self, data: &mut [u8], start: usize) -> Result<()> {
        Ok(self
            .file
            .read_exact_at(data, (self.data_start + start) as u64)?)
    }

    fn tensor_info(&self, name: &str) -> Result<&TensorInfo> {
        self.tensor_infos
            .get(name)
            .filter(|tensor_info| tensor_info.dtype == "BF16")
            .ok_or_else(|| Error::Msg(format!("o modelo não tem {name} em bf16")))
    }
}

fn tensor_infos(header: &[u8]) -> serde_json::Result<HashMap<String, TensorInfo>> {
    let mut parsed: HashMap<String, Value> = serde_json::from_slice(header)?;
    parsed.remove(METADATA_KEY);
    parsed
        .into_iter()
        .map(|(name, tensor_info)| Ok((name, serde_json::from_value(tensor_info)?)))
        .collect()
}
