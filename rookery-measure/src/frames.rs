use std::time::{Duration, Instant};

use rookery_ui::TileCount;

#[derive(Default)]
pub(crate) struct Frames {
    pub last: Option<Instant>,
    intervals: Vec<f64>,
    visible: usize,
    ready: usize,
    unfocused: usize,
}

pub(crate) fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

impl Frames {
    pub fn add(&mut self, interval: Duration, count: TileCount, is_focused: bool) {
        self.intervals.push(milliseconds(interval));
        self.visible += count.visible;
        self.ready += count.visible_ready;
        self.unfocused += usize::from(!is_focused);
    }

    pub fn report(&self, name: &str) -> Vec<String> {
        let mut intervals = self.intervals.clone();
        intervals.sort_by(f64::total_cmp);
        let Some(worst) = intervals.last() else {
            return vec![format!("{name}: NOT VALID, no frame was drawn")];
        };
        let total = intervals.len();
        let percentile = |part: f64| intervals[(total as f64 * part) as usize];
        let mut lines = vec![format!(
            "{name}: {total} frames, median {:.1} ms, 95% within {:.1} ms, 99% within {:.1} ms, worst {worst:.1} ms",
            percentile(0.5),
            percentile(0.95),
            percentile(0.99),
        )];
        if self.visible > 0 {
            lines.push(format!(
                "{name}: {:.1}% of the images were ready when they appeared",
                100.0 * self.ready as f64 / self.visible as f64
            ));
        }
        if self.unfocused > 0 {
            lines.push(format!(
                "{name}: NOT VALID, {} of {total} frames with the window out of focus, where the limit is 30 per second",
                self.unfocused
            ));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF_READY: TileCount = TileCount {
        visible: 4,
        visible_ready: 2,
        in_memory: 4,
    };

    fn a_hundred_frames(count: TileCount, unfocused: u64) -> Frames {
        let mut frames = Frames::default();
        for number in 1..=100 {
            frames.add(Duration::from_millis(number), count, number > unfocused);
        }
        frames
    }

    #[test]
    fn the_report_has_the_middle_and_the_slowest_frames() {
        assert_eq!(
            a_hundred_frames(HALF_READY, 0).report("slow"),
            [
                "slow: 100 frames, median 51.0 ms, 95% within 96.0 ms, 99% within 100.0 ms, worst 100.0 ms",
                "slow: 50.0% of the images were ready when they appeared",
            ]
        );
    }

    #[test]
    fn a_window_without_images_says_nothing_about_them() {
        let lines = a_hundred_frames(TileCount::default(), 0).report("typing");
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn frames_out_of_focus_make_the_part_not_valid() {
        let lines = a_hundred_frames(TileCount::default(), 3).report("typing");
        assert_eq!(
            lines[1],
            "typing: NOT VALID, 3 of 100 frames with the window out of focus, where the limit is 30 per second"
        );
    }

    #[test]
    fn no_frame_at_all_is_not_valid() {
        let lines = Frames::default().report("slow");
        assert_eq!(lines, ["slow: NOT VALID, no frame was drawn"]);
    }
}
