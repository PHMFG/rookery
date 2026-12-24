use crate::image::DecodedImage;
use crate::{Failure, Vector};

pub trait Embedder {
    fn embed_phrase(&self, phrase: &str) -> Result<Vector, Failure>;

    fn embed_text(
        &self,
        title: Option<&str>,
        text: &str,
        pause: &mut dyn FnMut(),
    ) -> Result<Vector, Failure>;

    fn embed_image(&self, image: &DecodedImage, pause: &mut dyn FnMut())
    -> Result<Vector, Failure>;
}
