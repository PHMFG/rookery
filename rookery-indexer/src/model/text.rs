use std::sync::Arc;

use candle_core::{D, DType, Device, Result, Tensor};
use candle_nn::{Linear, Module};

use super::Yield;
use super::layers::{
    FeedForward, RmsNorm, Rotation, attention, global_attention, linear, merge_heads, split_heads,
};
use super::weights::Weights;

pub(super) const WIDTH: usize = 512;
pub(super) const MAX_TEXT_TOKENS: usize = 2048;
const DIMENSIONS: usize = 768;
const HIDDEN: usize = 2048;
const LAYERS: usize = 24;
const HEADS: usize = 4;
const LOCAL_REACH: usize = 512;
const LAYERS_PER_PAUSE: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AttentionSpan {
    Local,
    Global,
}

impl AttentionSpan {
    const fn for_layer(layer: usize) -> Self {
        if layer % 6 == 5 {
            Self::Global
        } else {
            Self::Local
        }
    }

    const fn head_width(self) -> usize {
        match self {
            Self::Local => 256,
            Self::Global => 512,
        }
    }

    const fn key_heads(self) -> usize {
        match self {
            Self::Local => 2,
            Self::Global => 1,
        }
    }

    const fn base(self) -> f64 {
        match self {
            Self::Local => 1e4,
            Self::Global => 1e6,
        }
    }

    fn rotation(self, device: &Device) -> Result<Arc<Rotation>> {
        let positions = 0..MAX_TEXT_TOKENS as u32;
        Rotation::new(self.base(), self.head_width(), positions, device).map(Arc::new)
    }
}

struct Attention {
    query: Linear,
    key: Linear,
    value: Linear,
    output: Linear,
    query_norm: RmsNorm,
    key_norm: RmsNorm,
    value_norm: RmsNorm,
    rotation: Arc<Rotation>,
    span: AttentionSpan,
}

impl Attention {
    fn new(
        weights: &Weights,
        name: &str,
        span: AttentionSpan,
        rotation: Arc<Rotation>,
    ) -> Result<Self> {
        let head_width = span.head_width();
        let queries = HEADS * head_width;
        let keys = span.key_heads() * head_width;
        Ok(Self {
            query: linear(weights, &format!("{name}.q_proj"), WIDTH, queries)?,
            key: linear(weights, &format!("{name}.k_proj"), WIDTH, keys)?,
            value: linear(weights, &format!("{name}.v_proj"), WIDTH, keys)?,
            output: linear(weights, &format!("{name}.o_proj"), queries, WIDTH)?,
            query_norm: RmsNorm::new(weights, &format!("{name}.q_norm"), head_width)?,
            key_norm: RmsNorm::new(weights, &format!("{name}.k_norm"), head_width)?,
            value_norm: RmsNorm::unscaled(weights.device(), head_width)?,
            rotation,
            span,
        })
    }

    fn apply(&self, x: &Tensor, mask: Option<&Tensor>) -> Result<Tensor> {
        let keys = self.span.key_heads();
        let query = split_heads(&self.query.forward(x)?, HEADS)?;
        let key = split_heads(&self.key.forward(x)?, keys)?;
        let value = split_heads(&self.value.forward(x)?, keys)?;
        let query = self.rotation.apply(&self.query_norm.apply(&query)?)?;
        let key = self.rotation.apply(&self.key_norm.apply(&key)?)?;
        let value = self.value_norm.apply(&value)?;
        let mask = mask.filter(|_| self.span == AttentionSpan::Local);
        let mixed = match self.span {
            AttentionSpan::Local => attention(&query, &key, &value, mask)?,
            AttentionSpan::Global => global_attention(&query, &key, &value)?,
        };
        self.output.forward(&merge_heads(&mixed)?)
    }
}

struct PerLayerInput {
    gate: Linear,
    projection: Linear,
    norm: RmsNorm,
}

impl PerLayerInput {
    fn new(weights: &Weights, name: &str) -> Result<Self> {
        Ok(Self {
            gate: linear(
                weights,
                &format!("{name}.per_layer_input_gate"),
                WIDTH,
                WIDTH,
            )?,
            projection: linear(
                weights,
                &format!("{name}.per_layer_projection"),
                WIDTH,
                WIDTH,
            )?,
            norm: RmsNorm::new(weights, &format!("{name}.post_per_layer_input_norm"), WIDTH)?,
        })
    }

    fn apply(&self, x: &Tensor, signal: &Tensor) -> Result<Tensor> {
        let gate = (self.gate.forward(x)?.gelu()? * signal)?;
        x + self.norm.apply(&self.projection.forward(&gate)?)?
    }
}

struct Layer {
    before_attention: RmsNorm,
    attention: Attention,
    after_attention: RmsNorm,
    before_feed_forward: RmsNorm,
    feed_forward: FeedForward,
    after_feed_forward: RmsNorm,
    per_layer_input: PerLayerInput,
    scale: Tensor,
}

impl Layer {
    fn new(weights: &Weights, layer: usize, rotation: Arc<Rotation>) -> Result<Self> {
        let name = format!("language_model.layers.{layer}");
        let norm = |which: &str| RmsNorm::new(weights, &format!("{name}.{which}_layernorm"), WIDTH);
        let feed_forward = ["gate", "up", "down"].map(|which| format!("{name}.mlp.{which}_proj"));
        Ok(Self {
            before_attention: norm("input")?,
            attention: Attention::new(
                weights,
                &format!("{name}.self_attn"),
                AttentionSpan::for_layer(layer),
                rotation,
            )?,
            after_attention: norm("post_attention")?,
            before_feed_forward: norm("pre_feedforward")?,
            feed_forward: FeedForward::new(weights, feed_forward, WIDTH, HIDDEN)?,
            after_feed_forward: norm("post_feedforward")?,
            per_layer_input: PerLayerInput::new(weights, &format!("{name}.ple_block"))?,
            scale: weights.tensor(&format!("{name}.layer_scalar"), [1])?,
        })
    }

    fn apply(&self, x: &Tensor, signal: &Tensor, mask: Option<&Tensor>) -> Result<Tensor> {
        let attended = self
            .attention
            .apply(&self.before_attention.apply(x)?, mask)?;
        let x = (x + self.after_attention.apply(&attended)?)?;
        let mixed = self
            .feed_forward
            .apply(&self.before_feed_forward.apply(&x)?)?;
        let x = (&x + self.after_feed_forward.apply(&mixed)?)?;
        self.per_layer_input
            .apply(&x, signal)?
            .broadcast_mul(&self.scale)
    }
}

pub(super) struct TextTower {
    layers: Vec<Layer>,
    signals: Vec<Linear>,
    signal_norm: RmsNorm,
    norm: RmsNorm,
    output: Linear,
}

impl TextTower {
    pub fn open(weights: &Weights) -> Result<Self> {
        let local = AttentionSpan::Local.rotation(weights.device())?;
        let global = AttentionSpan::Global.rotation(weights.device())?;
        let layers = (0..LAYERS)
            .map(|layer| {
                let rotation = match AttentionSpan::for_layer(layer) {
                    AttentionSpan::Local => &local,
                    AttentionSpan::Global => &global,
                };
                Layer::new(weights, layer, Arc::clone(rotation))
            })
            .collect::<Result<_>>()?;
        let signal = weights.tensor(
            "language_model.ple.per_layer_model_projection.weight",
            [LAYERS * WIDTH, WIDTH],
        )?;
        Ok(Self {
            layers,
            signals: signal
                .chunk(LAYERS, 0)?
                .into_iter()
                .map(|part| Linear::new(part, None))
                .collect(),
            signal_norm: RmsNorm::new(
                weights,
                "language_model.ple.per_layer_projection_norm",
                WIDTH,
            )?,
            norm: RmsNorm::new(weights, "language_model.norm", WIDTH)?,
            output: linear(
                weights,
                "language_model.embedding_projection",
                WIDTH,
                DIMENSIONS,
            )?,
        })
    }

    pub fn embed_tokens(weights: &Weights, tokens: &[u32]) -> Result<Tensor> {
        let rows = weights.rows("language_model.embed_tokens.weight", tokens.iter().copied())?;
        rows * (WIDTH as f64).sqrt()
    }

    pub fn encode(&self, input: &Tensor, pause: Yield) -> Result<Vec<f32>> {
        let input = input.unsqueeze(0)?;
        let mask = local_mask(input.dim(1)?, input.device())?;
        let mut x = input.clone();
        for (done, (layer, signal)) in self.layers.iter().zip(&self.signals).enumerate() {
            if done > 0 && done.is_multiple_of(LAYERS_PER_PAUSE) {
                pause()?;
            }
            let signal = (signal.forward(&input)? / (WIDTH as f64).sqrt())?;
            let signal = self.signal_norm.apply(&signal)?;
            x = layer.apply(&x, &signal, mask.as_ref())?;
        }
        self.output
            .forward(&self.norm.apply(&x)?)?
            .to_dtype(DType::F32)?
            .mean(D::Minus2)?
            .squeeze(0)?
            .to_vec1()
    }
}

fn local_mask(tokens: usize, device: &Device) -> Result<Option<Tensor>> {
    if tokens <= LOCAL_REACH + 1 {
        return Ok(None);
    }
    let mask: Vec<f32> = (0..tokens)
        .flat_map(|from| {
            (0..tokens).map(move |to| {
                if from.abs_diff(to) <= LOCAL_REACH {
                    0.0
                } else {
                    f32::NEG_INFINITY
                }
            })
        })
        .collect();
    Tensor::from_vec(mask, (1, 1, tokens, tokens), &Device::Cpu)?
        .to_dtype(DType::BF16)?
        .to_device(device)
        .map(Some)
}
