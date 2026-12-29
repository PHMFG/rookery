use std::time::Duration;

use objc2_core_foundation::CFRetained;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetPixelFormatType, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
};

pub(crate) const FRAME_FORMAT: u32 = kCVPixelFormatType_420YpCbCr8BiPlanarFullRange;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoFrame {
    pixels: CFRetained<CVPixelBuffer>,
    shown_at: Duration,
}

impl VideoFrame {
    pub(crate) fn new(pixels: CFRetained<CVPixelBuffer>, shown_at: Duration) -> Option<Self> {
        (CVPixelBufferGetPixelFormatType(&pixels) == FRAME_FORMAT)
            .then_some(Self { pixels, shown_at })
    }

    pub const fn shown_at(&self) -> Duration {
        self.shown_at
    }
}

impl From<VideoFrame> for CFRetained<CVPixelBuffer> {
    fn from(frame: VideoFrame) -> Self {
        frame.pixels
    }
}
