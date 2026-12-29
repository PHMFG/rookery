use std::time::Duration;

const SECONDS_IN_AN_HOUR: u64 = 3_600;

pub(crate) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes) = (seconds / SECONDS_IN_AN_HOUR, seconds / 60 % 60);
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hour_only_shows_up_when_there_is_one() {
        let at = |seconds| clock(Duration::from_secs(seconds));
        assert_eq!(
            (at(0), at(9), at(75)),
            ("0:00".into(), "0:09".into(), "1:15".into())
        );
        assert_eq!((at(3_599), at(3_661)), ("59:59".into(), "1:01:01".into()));
    }
}
