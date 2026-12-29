use std::time::Duration;

use objc2_core_media::{CMTime, CMTimeFlags};

const PARTS_OF_A_SECOND: i32 = 60_000;

#[expect(
    unsafe_code,
    reason = "macOS only converts its own time through a C call"
)]
pub(crate) fn duration_of(time: CMTime) -> Duration {
    Duration::try_from_secs_f64(unsafe { time.seconds() }).unwrap_or_default()
}

pub(crate) fn moment(at: Duration) -> CMTime {
    seconds(at.as_secs_f64())
}

pub(crate) fn seconds(length: f64) -> CMTime {
    CMTime {
        value: (length * f64::from(PARTS_OF_A_SECOND)).round() as i64,
        timescale: PARTS_OF_A_SECOND,
        flags: CMTimeFlags::Valid,
        epoch: 0,
    }
}
