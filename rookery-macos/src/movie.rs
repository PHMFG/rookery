use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker};
use objc2_av_foundation::{
    AVMutableVideoComposition, AVMutableVideoCompositionInstruction,
    AVMutableVideoCompositionLayerInstruction, AVPlayer, AVPlayerItem, AVPlayerItemStatus,
    AVPlayerItemVideoOutput, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimariesKey,
    AVVideoColorPropertiesKey, AVVideoTransferFunction_IEC_sRGB, AVVideoTransferFunctionKey,
    AVVideoYCbCrMatrix_ITU_R_601_4, AVVideoYCbCrMatrixKey,
};
use objc2_core_foundation::{CFString, CGAffineTransform, CGSize};
use objc2_core_media::{CMTimeRange, kCMTimePositiveInfinity};
use objc2_core_video::{
    kCVPixelBufferHeightKey, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferMetalCompatibilityKey, kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};

use crate::Failure;
use crate::movie_file::{MovieFile, Picture};
use crate::size::Size;
use crate::time::{duration_of, moment};
use crate::video_frame::{FRAME_FORMAT, VideoFrame};

type Settings = NSDictionary<NSString, AnyObject>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    Nearby,
    Exact,
}

pub struct Movie {
    player: Retained<AVPlayer>,
    item: Retained<AVPlayerItem>,
    screen: Option<Screen>,
    seeks_under_way: Arc<AtomicUsize>,
}

struct Screen {
    picture: Picture,
    size: Size,
    frames: Retained<AVPlayerItemVideoOutput>,
}

#[expect(
    unsafe_code,
    reason = "the macOS player only has Objective-C calls, and `MainThreadMarker` proves they are made on the main thread"
)]
impl Movie {
    pub fn new(file: &MovieFile, side: u32) -> Result<Self, Failure> {
        let main_thread = MainThreadMarker::new().ok_or_else(|| {
            Failure::NotPlayable("a movie can only start on the main thread".to_owned())
        })?;
        autoreleasepool(|_| {
            let item = unsafe { AVPlayerItem::playerItemWithAsset(&file.asset, main_thread) };
            let screen = file
                .picture
                .map(|picture| Screen::new(&item, picture, side));
            let player = unsafe { AVPlayer::playerWithPlayerItem(Some(&item), main_thread) };
            Ok(Self {
                player,
                item,
                screen,
                seeks_under_way: Arc::default(),
            })
        })
    }

    pub fn play(&self) {
        unsafe { self.player.play() };
    }

    pub fn pause(&self) {
        unsafe { self.player.pause() };
    }

    pub fn is_playing(&self) -> bool {
        unsafe { self.player.rate() != 0.0 }
    }

    pub fn set_muted(&self, muted: bool) {
        unsafe { self.player.setMuted(muted) };
    }

    pub fn position(&self) -> Duration {
        duration_of(unsafe { self.player.currentTime() })
    }

    pub fn seek(&self, to: Duration, precision: Precision) {
        let tolerance = match precision {
            Precision::Nearby => unsafe { kCMTimePositiveInfinity },
            Precision::Exact => moment(Duration::ZERO),
        };
        self.seeks_under_way.fetch_add(1, Ordering::AcqRel);
        let under_way = Arc::clone(&self.seeks_under_way);
        let on_done = RcBlock::new(move |_arrived: Bool| {
            under_way.fetch_sub(1, Ordering::AcqRel);
        });
        unsafe {
            self.player
                .seekToTime_toleranceBefore_toleranceAfter_completionHandler(
                    moment(to),
                    tolerance,
                    tolerance,
                    &on_done,
                );
        }
    }

    pub fn is_seeking(&self) -> bool {
        self.seeks_under_way.load(Ordering::Acquire) > 0
    }

    pub fn resize(&mut self, side: u32) -> bool {
        let Some(screen) = &self.screen else {
            return false;
        };
        if screen.size == Screen::size_for(screen.picture, side) {
            return false;
        }
        let picture = screen.picture;
        unsafe { self.item.removeOutput(&screen.frames) };
        self.screen = Some(Screen::new(&self.item, picture, side));
        true
    }

    pub fn next_frame(&self) -> Option<VideoFrame> {
        let frames = &self.screen.as_ref()?.frames;
        let mut shown_at = moment(Duration::ZERO);
        let pixels = unsafe {
            let now = self.player.currentTime();
            if !frames.hasNewPixelBufferForItemTime(now) {
                return None;
            }
            frames.copyPixelBufferForItemTime_itemTimeForDisplay(now, &raw mut shown_at)
        }?;
        VideoFrame::new(pixels.into(), duration_of(shown_at))
    }

    pub fn failure(&self) -> Option<Failure> {
        let (status, error) = unsafe { (self.item.status(), self.item.error()) };
        (status == AVPlayerItemStatus::Failed).then(|| {
            Failure::NotPlayable(error.map_or_else(
                || "the system gave no reason".to_owned(),
                |error| error.localizedDescription().to_string(),
            ))
        })
    }
}

#[expect(
    unsafe_code,
    reason = "the macOS player keeps what it was given until it is told to let go"
)]
impl Drop for Movie {
    fn drop(&mut self) {
        unsafe {
            self.player.pause();
            if let Some(screen) = &self.screen {
                self.item.removeOutput(&screen.frames);
            }
            self.player.replaceCurrentItemWithPlayerItem(None);
        }
    }
}

impl Screen {
    #[expect(
        unsafe_code,
        reason = "the macOS player only has Objective-C calls, and the settings have the types it documents"
    )]
    fn new(item: &AVPlayerItem, picture: Picture, side: u32) -> Self {
        let size = Self::size_for(picture, side);
        let frames = unsafe {
            AVPlayerItemVideoOutput::initWithOutputSettings(
                AVPlayerItemVideoOutput::alloc(),
                Some(&frame_settings(size)),
            )
        };
        unsafe {
            if let Some(upright) = picture.upright {
                item.setVideoComposition(Some(&turned(picture, upright, size)));
            }
            item.addOutput(&frames);
        }
        Self {
            picture,
            size,
            frames,
        }
    }

    fn size_for(picture: Picture, side: u32) -> Size {
        picture.shown.fit_in(side).with_even_sides()
    }
}

#[expect(
    unsafe_code,
    reason = "the names and values of the settings are constants of macOS"
)]
fn frame_settings(size: Size) -> Retained<Settings> {
    let nothing: Retained<Settings> = NSDictionary::new();
    let mut names = unsafe {
        vec![
            name(kCVPixelBufferPixelFormatTypeKey),
            name(kCVPixelBufferWidthKey),
            name(kCVPixelBufferHeightKey),
            name(kCVPixelBufferMetalCompatibilityKey),
            name(kCVPixelBufferIOSurfacePropertiesKey),
        ]
    };
    let mut values: Vec<Retained<AnyObject>> = vec![
        NSNumber::new_u32(FRAME_FORMAT).into(),
        NSNumber::new_u32(size.width).into(),
        NSNumber::new_u32(size.height).into(),
        NSNumber::new_bool(true).into(),
        nothing.into(),
    ];
    if let (Some(key), Some(color)) = (unsafe { AVVideoColorPropertiesKey }, window_color()) {
        names.push(key.into());
        values.push(color.into());
    }
    let names: Vec<&NSString> = names.iter().map(|name| &**name).collect();
    NSDictionary::from_retained_objects(&names, &values)
}

#[expect(
    unsafe_code,
    reason = "the names and values of the colors are constants of macOS"
)]
fn window_color() -> Option<Retained<NSDictionary<NSString, NSString>>> {
    let (names, values) = unsafe {
        (
            [
                AVVideoColorPrimariesKey?,
                AVVideoTransferFunctionKey?,
                AVVideoYCbCrMatrixKey?,
            ],
            [
                AVVideoColorPrimaries_ITU_R_709_2?,
                AVVideoTransferFunction_IEC_sRGB?,
                AVVideoYCbCrMatrix_ITU_R_601_4?,
            ],
        )
    };
    Some(NSDictionary::from_slices(&names, &values))
}

#[expect(
    unsafe_code,
    reason = "macOS turns a movie through a list of Objective-C instructions"
)]
fn turned(
    picture: Picture,
    upright: CGAffineTransform,
    size: Size,
) -> Retained<AVMutableVideoComposition> {
    let (across, down) = (
        f64::from(size.width) / f64::from(picture.shown.width),
        f64::from(size.height) / f64::from(picture.shown.height),
    );
    let reduced = CGAffineTransform {
        a: upright.a * across,
        b: upright.b * down,
        c: upright.c * across,
        d: upright.d * down,
        tx: upright.tx * across,
        ty: upright.ty * down,
    };
    unsafe {
        let layer = AVMutableVideoCompositionLayerInstruction::videoCompositionLayerInstruction();
        layer.setTrackID(picture.track);
        layer.setTransform_atTime(reduced, moment(Duration::ZERO));
        let instruction = AVMutableVideoCompositionInstruction::videoCompositionInstruction();
        instruction.setTimeRange(CMTimeRange {
            start: moment(Duration::ZERO),
            duration: kCMTimePositiveInfinity,
        });
        instruction.setLayerInstructions(&NSArray::from_retained_slice(&[layer.into_super()]));
        let composition = AVMutableVideoComposition::videoComposition();
        composition.setRenderSize(CGSize {
            width: f64::from(size.width),
            height: f64::from(size.height),
        });
        composition.setFrameDuration(moment(Duration::from_secs_f32(
            picture.frames_per_second.recip(),
        )));
        composition.setInstructions(&NSArray::from_retained_slice(&[
            ProtocolObject::from_retained(instruction),
        ]));
        composition
    }
}

fn name(key: &CFString) -> Retained<NSString> {
    NSString::from_str(&key.to_string())
}
