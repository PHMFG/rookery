use candle_core::{DType, Device, Result, Tensor};
use candle_nn::{Linear, Module};

use super::layers::{FeedForward, RmsNorm, Rotation, attention, linear, merge_heads, split_heads};
use super::weights::Weights;
use super::{Yield, text};
use crate::image::{DecodedImage, PATCH_SIDE, PATCHES_PER_BLOCK};

const WIDTH: usize = 768;
const HIDDEN: usize = 3072;
const LAYERS: usize = 16;
const HEADS: usize = 12;
const HEAD_WIDTH: usize = WIDTH / HEADS;
const BASE: f64 = 100.0;
const POSITIONS: u32 = 10_240;
const CHANNELS: usize = 3;
const LAYERS_PER_PAUSE: usize = 2;

struct Grid {
    columns: Rotation,
    rows: Rotation,
}

impl Grid {
    fn apply(&self, x: &Tensor) -> Result<Tensor> {
        let halves = x.chunk(2, 3)?;
        let [column, row] = halves.as_slice() else {
            candle_core::bail!("a imagem precisa de duas metades por cabeça");
        };
        Tensor::cat(&[self.columns.apply(column)?, self.rows.apply(row)?], 3)
    }
}

struct Layer {
    before_attention: RmsNorm,
    query: Linear,
    key: Linear,
    value: Linear,
    output: Linear,
    query_norm: RmsNorm,
    key_norm: RmsNorm,
    value_norm: RmsNorm,
    after_attention: RmsNorm,
    before_feed_forward: RmsNorm,
    feed_forward: FeedForward,
    after_feed_forward: RmsNorm,
}

impl Layer {
    fn new(weights: &Weights, layer: usize) -> Result<Self> {
        let name = format!("vision_tower.encoder.layers.{layer}");
        let norm = |which: &str| RmsNorm::new(weights, &format!("{name}.{which}_layernorm"), WIDTH);
        let projection = |which: &str| {
            let name = format!("{name}.self_attn.{which}_proj.linear");
            linear(weights, &name, WIDTH, WIDTH)
        };
        let feed_forward =
            ["gate", "up", "down"].map(|which| format!("{name}.mlp.{which}_proj.linear"));
        Ok(Self {
            before_attention: norm("input")?,
            query: projection("q")?,
            key: projection("k")?,
            value: projection("v")?,
            output: projection("o")?,
            query_norm: RmsNorm::new(weights, &format!("{name}.self_attn.q_norm"), HEAD_WIDTH)?,
            key_norm: RmsNorm::new(weights, &format!("{name}.self_attn.k_norm"), HEAD_WIDTH)?,
            value_norm: RmsNorm::unscaled(weights.device(), HEAD_WIDTH)?,
            after_attention: norm("post_attention")?,
            before_feed_forward: norm("pre_feedforward")?,
            feed_forward: FeedForward::new(weights, feed_forward, WIDTH, HIDDEN)?,
            after_feed_forward: norm("post_feedforward")?,
        })
    }

    fn attention(&self, x: &Tensor, grid: &Grid) -> Result<Tensor> {
        let query = split_heads(&self.query.forward(x)?, HEADS)?;
        let key = split_heads(&self.key.forward(x)?, HEADS)?;
        let value = split_heads(&self.value.forward(x)?, HEADS)?;
        let query = grid.apply(&self.query_norm.apply(&query)?)?;
        let key = grid.apply(&self.key_norm.apply(&key)?)?;
        let value = self.value_norm.apply(&value)?;
        let mixed = attention(&query, &key, &value, None)?;
        self.output.forward(&merge_heads(&mixed)?)
    }

    fn apply(&self, x: &Tensor, grid: &Grid) -> Result<Tensor> {
        let attended = self.attention(&self.before_attention.apply(x)?, grid)?;
        let x = (x + self.after_attention.apply(&attended)?)?;
        let mixed = self
            .feed_forward
            .apply(&self.before_feed_forward.apply(&x)?)?;
        &x + self.after_feed_forward.apply(&mixed)?
    }
}

pub(super) struct VisionTower {
    input: Linear,
    layers: Vec<Layer>,
    norm: RmsNorm,
    output: Linear,
}

impl VisionTower {
    pub fn open(weights: &Weights) -> Result<Self> {
        let patch_values = PATCH_SIDE as usize * PATCH_SIDE as usize * CHANNELS;
        Ok(Self {
            input: linear(
                weights,
                "vision_tower.patch_embedder.input_proj",
                patch_values,
                WIDTH,
            )?,
            layers: (0..LAYERS)
                .map(|layer| Layer::new(weights, layer))
                .collect::<Result<_>>()?,
            norm: RmsNorm::unscaled(weights.device(), WIDTH)?,
            output: linear(
                weights,
                "embed_vision.embedding_projection",
                WIDTH,
                text::WIDTH,
            )?,
        })
    }

    pub fn encode(&self, weights: &Weights, image: &DecodedImage, pause: Yield) -> Result<Tensor> {
        let (columns, rows) = image.patch_grid();
        let device = weights.device();
        let column = || (0..rows).flat_map(move |_| 0..columns);
        let row = || (0..rows).flat_map(move |row| (0..columns).map(move |_| row));
        let grid = Grid {
            columns: Rotation::new(BASE, HEAD_WIDTH / 2, column(), device)?,
            rows: Rotation::new(BASE, HEAD_WIDTH / 2, row(), device)?,
        };
        let position_embedding = (position_embeddings(weights, 0, columns, column())?
            + position_embeddings(weights, POSITIONS, rows, row())?)?;
        let mut x =
            (self.input.forward(&patches(image, device)?)? + position_embedding)?.unsqueeze(0)?;
        for (done, layer) in self.layers.iter().enumerate() {
            if done > 0 && done.is_multiple_of(LAYERS_PER_PAUSE) {
                pause()?;
            }
            x = layer.apply(&x, &grid)?;
        }
        let blocks = merge_patches(&x.squeeze(0)?, columns as usize, rows as usize)?;
        self.output.forward(&self.norm.apply(&blocks)?)
    }
}

fn position_embeddings(
    weights: &Weights,
    first: u32,
    count: u32,
    order: impl Iterator<Item = u32>,
) -> Result<Tensor> {
    let table = weights.rows(
        "vision_tower.patch_embedder.position_embedding_table",
        first..first + count,
    )?;
    let order: Vec<u32> = order.collect();
    let total = order.len();
    table.index_select(&Tensor::from_vec(order, total, weights.device())?, 0)
}

fn patches(image: &DecodedImage, device: &Device) -> Result<Tensor> {
    let (columns, rows) = image.patch_grid();
    let (columns, rows) = (columns as usize, rows as usize);
    let side = PATCH_SIDE as usize;
    let values: Vec<f32> = image
        .colors()
        .iter()
        .map(|color| f32::from(*color) / 127.5 - 1.0)
        .collect();
    Tensor::from_vec(
        values,
        &[rows, side, columns, side * CHANNELS],
        &Device::Cpu,
    )?
    .transpose(1, 2)?
    .contiguous()?
    .reshape((rows * columns, side * side * CHANNELS))?
    .to_dtype(DType::BF16)?
    .to_device(device)
}

fn merge_patches(x: &Tensor, columns: usize, rows: usize) -> Result<Tensor> {
    let side = PATCHES_PER_BLOCK as usize;
    let x = x
        .to_dtype(DType::F32)?
        .reshape((rows / side, side, columns / side, side, WIDTH))?
        .mean((1, 3))?
        .reshape((rows * columns / (side * side), WIDTH))?;
    (x * (WIDTH as f64).sqrt())?.to_dtype(DType::BF16)
}
