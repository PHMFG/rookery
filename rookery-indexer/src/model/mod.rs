mod centers;
mod files;
mod layers;
mod text;
mod vision;
mod vocabulary;
mod weights;

use std::cell::OnceCell;
use std::path::Path;

use candle_core::{Device, Error, Result, Tensor};
use objc2::rc::autoreleasepool;

use crate::image::DecodedImage;
use crate::{Embedder, Failure, Vector};
use centers::{Centers, Source};
pub use files::verify_model;
use text::{MAX_TEXT_TOKENS, TextTower};
use vision::VisionTower;
use vocabulary::Vocabulary;
use weights::Weights;

const BOS: u32 = 2;
const EOS: u32 = 1;
const IMAGE_START: u32 = 255_999;
const IMAGE_END: u32 = 258_882;

type Yield<'a> = &'a mut dyn FnMut() -> Result<()>;

pub struct Model {
    weights: Weights,
    vocabulary: Vocabulary,
    text: TextTower,
    vision: OnceCell<VisionTower>,
    centers: Centers,
}

impl Model {
    pub fn open(folder: &Path) -> std::result::Result<Self, Failure> {
        let weights = files::WEIGHTS.find(folder)?;
        let vocabulary = files::VOCABULARY.find(folder)?;
        Ok(autoreleasepool(|_| Self::load(&weights, &vocabulary))?)
    }

    pub fn without_centers(folder: &Path) -> std::result::Result<Self, Failure> {
        Ok(Self {
            centers: Centers::NONE,
            ..Self::open(folder)?
        })
    }

    fn load(weights: &Path, vocabulary: &Path) -> Result<Self> {
        let weights = Weights::open(weights, Device::new_metal(0)?)?;
        let vocabulary = Vocabulary::open(vocabulary)?;
        let text = TextTower::open(&weights)?;
        Ok(Self {
            weights,
            vocabulary,
            text,
            vision: OnceCell::new(),
            centers: Centers::bundled(),
        })
    }

    fn text(&self, text: &str, pause: Yield) -> Result<Vec<f32>> {
        let tokens = self.vocabulary.tokenize(text, MAX_TEXT_TOKENS);
        let input = TextTower::embed_tokens(&self.weights, &tokens)?;
        self.text.encode(&input, pause)
    }

    fn image(&self, image: &DecodedImage, pause: Yield) -> Result<Vec<f32>> {
        let image_tokens = self.vision()?.encode(&self.weights, image, pause)?;
        let before = TextTower::embed_tokens(&self.weights, &[BOS, IMAGE_START])?;
        let after = TextTower::embed_tokens(&self.weights, &[IMAGE_END, EOS])?;
        self.text
            .encode(&Tensor::cat(&[before, image_tokens, after], 0)?, pause)
    }

    fn vision(&self) -> Result<&VisionTower> {
        if let Some(vision) = self.vision.get() {
            return Ok(vision);
        }
        let vision = VisionTower::open(&self.weights)?;
        Ok(self.vision.get_or_init(|| vision))
    }

    fn embed(
        &self,
        source: Source,
        run: impl FnOnce() -> Result<Vec<f32>>,
    ) -> std::result::Result<Vector, Failure> {
        let mut numbers = autoreleasepool(|_| run())?;
        self.centers.subtract(source, &mut numbers);
        Vector::new(&numbers)
            .ok_or_else(|| Failure::Unreadable("the model did not return a valid vector".into()))
    }

    fn sync_then(&self, pause: &mut dyn FnMut()) -> Result<()> {
        self.weights.device().synchronize()?;
        pause();
        Ok(())
    }
}

impl Embedder for Model {
    fn embed_phrase(&self, phrase: &str) -> std::result::Result<Vector, Failure> {
        let text = format!("task: search result | query: {phrase}");
        self.embed(Source::Phrase, || self.text(&text, &mut || Ok(())))
    }

    fn embed_text(
        &self,
        title: Option<&str>,
        text: &str,
        pause: &mut dyn FnMut(),
    ) -> std::result::Result<Vector, Failure> {
        let text = format!("title: {} | text: {text}", title.unwrap_or("none"));
        self.embed(Source::Text, || {
            self.text(&text, &mut || self.sync_then(pause))
        })
    }

    fn embed_image(
        &self,
        image: &DecodedImage,
        pause: &mut dyn FnMut(),
    ) -> std::result::Result<Vector, Failure> {
        self.embed(Source::Image, || {
            self.image(image, &mut || self.sync_then(pause))
        })
    }
}

impl From<Error> for Failure {
    fn from(cause: Error) -> Self {
        Self::Model(cause.to_string())
    }
}
