#![doc = include_str!("../../docs/public/macos.md")]

mod bitmap;
mod block;
mod error;
mod model;
mod movie;
mod movie_file;
mod movie_frames;
mod pdf;
mod photo;
mod preview;
mod size;
mod time;
mod video_frame;

pub use bitmap::Bitmap;
pub use block::{Block, ModelVertex};
pub use error::Failure;
pub use model::{
    CameraRow, ModelCamera, ModelFrame, ModelMesh, ModelPart, ModelRenderer, is_whole_image,
};
pub use movie::{Movie, Precision};
pub use movie_file::MovieFile;
pub use movie_frames::{MovieFrame, movie_frames};
pub use pdf::pdf_text;
pub use photo::{Photo, open_photo};
pub use preview::{draw, paint};
pub use video_frame::VideoFrame;
