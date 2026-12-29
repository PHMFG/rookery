use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2_av_foundation::AVAssetImageGenerator;
use objc2_core_foundation::CGSize;
use objc2_core_graphics::CGImage;
use objc2_core_media::CMTime;
use objc2_foundation::NSError;

use crate::preview::cause;
use crate::time::{duration_of, moment, seconds};
use crate::{Bitmap, Failure, MovieFile};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovieFrame {
    pub shown_at: Duration,
    pub bitmap: Bitmap,
}

pub fn movie_frames(
    file: &MovieFile,
    moments: impl IntoIterator<Item = Duration>,
    side: u32,
    timeout: Duration,
) -> impl Iterator<Item = Result<MovieFrame, Failure>> {
    let generator = generator(file, side);
    let last = last_frame(file);
    moments
        .into_iter()
        .map(move |at| frame_at(&generator, at.min(last), timeout))
}

fn last_frame(file: &MovieFile) -> Duration {
    let one_frame = file.picture.map_or(Duration::ZERO, |picture| {
        Duration::from_secs_f32(picture.frames_per_second.recip())
    });
    file.duration().saturating_sub(one_frame)
}

#[expect(
    unsafe_code,
    reason = "the macOS media reader only has Objective-C calls"
)]
fn generator(file: &MovieFile, side: u32) -> Retained<AVAssetImageGenerator> {
    let side = f64::from(side.max(1));
    unsafe {
        let generator = AVAssetImageGenerator::assetImageGeneratorWithAsset(&file.asset);
        generator.setAppliesPreferredTrackTransform(true);
        generator.setMaximumSize(CGSize {
            width: side,
            height: side,
        });
        generator.setRequestedTimeToleranceBefore(seconds(0.0));
        generator.setRequestedTimeToleranceAfter(seconds(0.0));
        generator
    }
}

#[expect(
    unsafe_code,
    reason = "the macOS media reader only has Objective-C calls, and hands over pointers that can be null"
)]
fn frame_at(
    generator: &AVAssetImageGenerator,
    at: Duration,
    timeout: Duration,
) -> Result<MovieFrame, Failure> {
    autoreleasepool(|_| {
        let (sender, receiver) = mpsc::channel();
        let on_done = RcBlock::new(
            move |image: *mut CGImage, shown_at: CMTime, error: *mut NSError| {
                let bitmap = unsafe { image.as_ref() }.and_then(Bitmap::in_srgb);
                let reply = bitmap
                    .map(|bitmap| MovieFrame {
                        shown_at: duration_of(shown_at),
                        bitmap,
                    })
                    .ok_or_else(|| {
                        let cause = cause(error).unwrap_or_else(|| "no image".to_owned());
                        Failure::NotPlayable(cause)
                    });
                let _nobody_is_waiting = sender.send(reply);
            },
        );
        unsafe {
            generator.generateCGImageAsynchronouslyForTime_completionHandler(moment(at), &on_done);
        }
        receiver.recv_timeout(timeout).unwrap_or_else(|_| {
            unsafe { generator.cancelAllCGImageGeneration() };
            Err(Failure::TimedOut)
        })
    })
}
