use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAssetTrack, AVAsynchronousKeyValueLoading, AVMediaType, AVMediaTypeAudio, AVMediaTypeVideo,
    AVURLAsset, AVURLAssetPreferPreciseDurationAndTimingKey,
};
use objc2_core_foundation::{CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSString};

use crate::Failure;
use crate::preview::{cause, file_url};
use crate::size::Size;
use crate::time::duration_of;

const LOADED_FIRST: [&str; 2] = ["duration", "playable"];
const USUAL_FRAMES_PER_SECOND: f32 = 30.0;
const AN_INSTANT: Duration = Duration::from_millis(1);

pub struct MovieFile {
    pub(crate) asset: Retained<AVURLAsset>,
    pub(crate) picture: Option<Picture>,
    duration: Duration,
    has_sound: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Picture {
    pub track: i32,
    pub shown: Size,
    pub upright: Option<CGAffineTransform>,
    pub frames_per_second: f32,
    starts: Duration,
    ends: Duration,
}

impl MovieFile {
    #[expect(
        unsafe_code,
        reason = "the macOS media reader only has Objective-C calls, and its values are read after it says they are loaded"
    )]
    pub fn open(source: &Path, timeout: Duration) -> Result<Self, Failure> {
        autoreleasepool(|_| {
            let asset = unsafe {
                AVURLAsset::URLAssetWithURL_options(&file_url(source), Some(&exact_times()))
            };
            wait_for_values(&asset, timeout)?;
            let picture = unsafe { AVMediaTypeVideo }
                .map(|video| first_track(&asset, video, timeout, Picture::of))
                .transpose()?
                .flatten();
            let has_sound = unsafe { AVMediaTypeAudio }
                .map(|audio| first_track(&asset, audio, timeout, |_| ()))
                .transpose()?
                .is_some_and(|track| track.is_some());
            if picture.is_none() && !has_sound || !unsafe { asset.isPlayable() } {
                return Err(Failure::NotPlayable(
                    "it has no picture or sound that the system reads".to_owned(),
                ));
            }
            Ok(Self {
                duration: duration_of(unsafe { asset.duration() }),
                asset,
                picture,
                has_sound,
            })
        })
    }

    pub const fn duration(&self) -> Duration {
        self.duration
    }

    pub const fn has_sound(&self) -> bool {
        self.has_sound
    }

    pub fn dimensions(&self) -> Option<(u32, u32)> {
        self.picture
            .map(|picture| (picture.shown.width, picture.shown.height))
    }
}

impl Picture {
    #[expect(
        unsafe_code,
        reason = "the macOS media reader only has Objective-C calls"
    )]
    fn of(track: &AVAssetTrack) -> Self {
        let (stored, turn, rate) = unsafe {
            (
                track.naturalSize(),
                track.preferredTransform(),
                track.nominalFrameRate(),
            )
        };
        let (starts, ends) = times_with_picture(track);
        let stored = CGRect {
            origin: CGPoint::ZERO,
            size: stored,
        };
        let turned = area_after(turn, stored.size);
        Self {
            track: unsafe { track.trackID() },
            shown: Size {
                width: turned.size.width.round() as u32,
                height: turned.size.height.round() as u32,
            },
            upright: (!is_identity(turn)).then_some(CGAffineTransform {
                tx: turn.tx - turned.origin.x,
                ty: turn.ty - turned.origin.y,
                ..turn
            }),
            frames_per_second: if rate > 0.0 {
                rate
            } else {
                USUAL_FRAMES_PER_SECOND
            },
            starts,
            ends,
        }
    }

    pub fn nearest_moment(&self, at: Duration) -> Duration {
        let on_the_last_frame = self.ends.saturating_sub(AN_INSTANT);
        at.min(on_the_last_frame).max(self.starts)
    }
}

#[expect(
    unsafe_code,
    reason = "the macOS media reader only has Objective-C calls"
)]
fn times_with_picture(track: &AVAssetTrack) -> (Duration, Duration) {
    let (whole, segments) = unsafe { (track.timeRange(), track.segments()) };
    let start = segments
        .to_vec()
        .into_iter()
        .find(|segment| unsafe { !segment.isEmpty() })
        .map_or(whole.start, |segment| {
            unsafe { segment.timeMapping() }.target.start
        });
    let end = duration_of(whole.start) + duration_of(whole.duration);
    (duration_of(start), end)
}

fn is_identity(turn: CGAffineTransform) -> bool {
    [turn.a, turn.b, turn.c, turn.d] == [1.0, 0.0, 0.0, 1.0]
}

fn area_after(turn: CGAffineTransform, size: CGSize) -> CGRect {
    let corners = [
        (0.0, 0.0),
        (size.width, 0.0),
        (0.0, size.height),
        (size.width, size.height),
    ]
    .map(|(x, y)| {
        (
            turn.a * x + turn.c * y + turn.tx,
            turn.b * x + turn.d * y + turn.ty,
        )
    });
    let least =
        |axis: fn((f64, f64)) -> f64| corners.map(axis).into_iter().fold(f64::MAX, f64::min);
    let most = |axis: fn((f64, f64)) -> f64| corners.map(axis).into_iter().fold(f64::MIN, f64::max);
    let (x, y) = (least(|corner| corner.0), least(|corner| corner.1));
    CGRect {
        origin: CGPoint { x, y },
        size: CGSize {
            width: most(|corner| corner.0) - x,
            height: most(|corner| corner.1) - y,
        },
    }
}

#[expect(
    unsafe_code,
    reason = "the macOS media reader only has Objective-C calls"
)]
fn wait_for_values(asset: &AVURLAsset, timeout: Duration) -> Result<(), Failure> {
    let (sender, receiver) = mpsc::channel();
    let on_done = RcBlock::new(move || {
        let _nobody_is_waiting = sender.send(());
    });
    let names = LOADED_FIRST.map(NSString::from_str);
    unsafe {
        asset.loadValuesAsynchronouslyForKeys_completionHandler(
            &NSArray::from_retained_slice(&names),
            Some(&on_done),
        );
    }
    receiver
        .recv_timeout(timeout)
        .map_err(|_| Failure::TimedOut)
}

#[expect(
    unsafe_code,
    reason = "the macOS media reader only has Objective-C calls, and hands over pointers that can be null"
)]
fn first_track<T: Send + 'static>(
    asset: &AVURLAsset,
    kind: &AVMediaType,
    timeout: Duration,
    read: fn(&AVAssetTrack) -> T,
) -> Result<Option<T>, Failure> {
    let (sender, receiver) = mpsc::channel();
    let on_done = RcBlock::new(
        move |tracks: *mut NSArray<AVAssetTrack>, error: *mut NSError| {
            let reply = unsafe { tracks.as_ref() }
                .map(|tracks| tracks.firstObject().map(|track| read(&track)))
                .ok_or_else(|| {
                    Failure::NotPlayable(cause(error).unwrap_or_else(|| "no answer".to_owned()))
                });
            let _nobody_is_waiting = sender.send(reply);
        },
    );
    unsafe { asset.loadTracksWithMediaType_completionHandler(kind, &on_done) };
    receiver
        .recv_timeout(timeout)
        .unwrap_or(Err(Failure::TimedOut))
}

#[expect(unsafe_code, reason = "the name of the option is a constant of macOS")]
fn exact_times() -> Retained<NSDictionary<NSString, AnyObject>> {
    let name = unsafe { AVURLAssetPreferPreciseDurationAndTimingKey };
    let wanted: Retained<AnyObject> = NSNumber::new_bool(true).into();
    NSDictionary::from_retained_objects(&[name], &[wanted])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_turned_a_quarter_has_its_sides_swapped() {
        let quarter = CGAffineTransform {
            a: 0.0,
            b: 1.0,
            c: -1.0,
            d: 0.0,
            tx: 0.0,
            ty: 0.0,
        };
        let turned = area_after(
            quarter,
            CGSize {
                width: 1920.0,
                height: 1080.0,
            },
        );
        assert_eq!((turned.size.width, turned.size.height), (1080.0, 1920.0));
        assert_eq!((turned.origin.x, turned.origin.y), (-1080.0, 0.0));
    }
}
