use candle_core::{DType, Device, Result, Tensor};
use candle_nn::{Linear, Module};

use super::weights::Weights;

const MIN_DIVISOR: f32 = 1e-6;

pub(super) fn linear(
    weights: &Weights,
    name: &str,
    in_width: usize,
    out_width: usize,
) -> Result<Linear> {
    let weight = weights.tensor(&format!("{name}.weight"), [out_width, in_width])?;
    Ok(Linear::new(weight, None))
}

pub(super) struct RmsNorm {
    scale: Tensor,
}

impl RmsNorm {
    pub fn new(weights: &Weights, name: &str, size: usize) -> Result<Self> {
        let scale = weights.tensor(&format!("{name}.weight"), [size])?;
        Ok(Self { scale })
    }

    pub fn unscaled(device: &Device, size: usize) -> Result<Self> {
        let scale = Tensor::ones(size, DType::BF16, device)?;
        Ok(Self { scale })
    }

    pub fn apply(&self, x: &Tensor) -> Result<Tensor> {
        candle_nn::ops::rms_norm(&x.contiguous()?, &self.scale, MIN_DIVISOR)
    }
}

pub(super) struct Rotation {
    cosine: Tensor,
    sine: Tensor,
}

impl Rotation {
    pub fn new(
        base: f64,
        head_width: usize,
        positions: impl IntoIterator<Item = u32>,
        device: &Device,
    ) -> Result<Self> {
        let frequencies: Vec<f32> = (0..head_width / 2)
            .map(|i| base.powf(-2.0 * i as f64 / head_width as f64) as f32)
            .collect();
        let angles: Vec<f32> = positions
            .into_iter()
            .flat_map(|position| frequencies.iter().map(move |f| position as f32 * f))
            .collect();
        let shape = (angles.len() / frequencies.len(), frequencies.len());
        let angles = Tensor::from_vec(angles, shape, &Device::Cpu)?;
        let on_device = |x: Tensor| x.to_dtype(DType::BF16)?.to_device(device);
        Ok(Self {
            cosine: on_device(angles.cos()?)?,
            sine: on_device(angles.sin()?)?,
        })
    }

    pub fn apply(&self, x: &Tensor) -> Result<Tensor> {
        candle_nn::rotary_emb::rope(&x.contiguous()?, &self.cosine, &self.sine)
    }
}

pub(super) struct FeedForward {
    gate: Linear,
    up: Linear,
    down: Linear,
}

impl FeedForward {
    pub fn new(
        weights: &Weights,
        [gate, up, down]: [String; 3],
        width: usize,
        hidden: usize,
    ) -> Result<Self> {
        Ok(Self {
            gate: linear(weights, &gate, width, hidden)?,
            up: linear(weights, &up, width, hidden)?,
            down: linear(weights, &down, hidden, width)?,
        })
    }

    pub fn apply(&self, x: &Tensor) -> Result<Tensor> {
        let gate = self.gate.forward(x)?.gelu()?;
        self.down.forward(&(gate * self.up.forward(x)?)?)
    }
}

pub(super) fn split_heads(x: &Tensor, heads: usize) -> Result<Tensor> {
    let (batch, tokens, width) = x.dims3()?;
    x.reshape((batch, tokens, heads, width / heads))?
        .transpose(1, 2)
}

pub(super) fn merge_heads(x: &Tensor) -> Result<Tensor> {
    x.transpose(1, 2)?.contiguous()?.flatten_from(2)
}

pub(super) fn attention(
    query: &Tensor,
    key: &Tensor,
    value: &Tensor,
    mask: Option<&Tensor>,
) -> Result<Tensor> {
    let mask = mask
        .map(|mask| {
            let (batch, heads, queries, _) = query.dims4()?;
            mask.broadcast_as((batch, heads, queries, key.dim(2)?))
        })
        .transpose()?;
    candle_nn::ops::sdpa(query, key, value, mask.as_ref(), false, 1.0, 1.0)
}

pub(super) fn global_attention(query: &Tensor, key: &Tensor, value: &Tensor) -> Result<Tensor> {
    let (batch, heads, _, _) = query.dims4()?;
    let repeated = |x: &Tensor| {
        let (_, _, tokens, head_width) = x.dims4()?;
        x.broadcast_as((batch, heads, tokens, head_width))?
            .contiguous()
    };
    let weights = query.matmul(&repeated(key)?.transpose(2, 3)?)?;
    candle_nn::ops::softmax_last_dim(&weights)?.matmul(&repeated(value)?)
}
