use rookery_tokens::Curve;

const MAX_OVERSHOOT: f32 = 12.0;
const SEARCH_STEPS: usize = 24;

pub(crate) fn progress(curve: Curve, time: f32) -> f32 {
    if time <= 0.0 {
        return 0.0;
    }
    if time >= 1.0 {
        return 1.0;
    }
    let (mut smallest, mut largest) = (0.0, 1.0);
    for _ in 0..SEARCH_STEPS {
        let middle = (smallest + largest) / 2.0;
        if on_axis(curve.x1, curve.x2, middle) < time {
            smallest = middle;
        } else {
            largest = middle;
        }
    }
    on_axis(curve.y1, curve.y2, (smallest + largest) / 2.0)
}

fn on_axis(first: f32, second: f32, point: f32) -> f32 {
    let missing = 1.0 - point;
    3.0 * missing * missing * point * first
        + 3.0 * missing * point * point * second
        + point * point * point
}

pub(crate) fn between(start: f32, end: f32, progress: f32) -> f32 {
    let route = end - start;
    if progress <= 1.0 {
        return start + route * progress;
    }
    let crossfade = ((progress - 1.0) * route.abs()).min(MAX_OVERSHOOT);
    end + crossfade * route.signum()
}

pub(crate) fn span(time: f32, start: f32, end: f32) -> f32 {
    ((time - start) / (end - start)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use rookery_tokens::curve;

    use super::*;

    fn points(curve: Curve) -> Vec<f32> {
        (0..=100)
            .map(|part| progress(curve, part as f32 / 100.0))
            .collect()
    }

    fn largest(curve: Curve) -> f32 {
        points(curve).into_iter().fold(0.0, f32::max)
    }

    #[test]
    fn every_curve_starts_at_zero_and_reaches_one() {
        for curve in [
            curve::S,
            curve::EASE_OUT,
            curve::EASE_IN,
            curve::SPRING,
            curve::SPRING_SHORT,
        ] {
            assert_eq!((progress(curve, 0.0), progress(curve, 1.0)), (0.0, 1.0));
            assert_eq!((progress(curve, -1.0), progress(curve, 9.0)), (0.0, 1.0));
        }
    }

    #[test]
    fn ease_out_runs_at_the_start_and_ease_in_at_the_end() {
        assert!(progress(curve::EASE_OUT, 0.25) > 0.6);
        assert!(progress(curve::EASE_IN, 0.75) < 0.4);
        assert!((progress(curve::S, 0.5) - 0.6).abs() < 0.12);
    }

    #[test]
    fn only_springs_overshoot_and_they_overshoot_once() {
        for curve in [curve::S, curve::EASE_OUT, curve::EASE_IN] {
            assert!(largest(curve) <= 1.0);
            assert!(points(curve).is_sorted());
        }
        assert!((largest(curve::SPRING) - 1.08).abs() < 0.01);
        assert!((largest(curve::SPRING_SHORT) - 1.03).abs() < 0.015);
        for curve in [curve::SPRING, curve::SPRING_SHORT] {
            let points = points(curve);
            let turns = points
                .windows(3)
                .filter(|triple| triple[1] > triple[0] && triple[1] >= triple[2])
                .count();
            assert_eq!(turns, 1);
        }
    }

    #[test]
    fn long_route_overshoots_by_twelve_at_most() {
        assert_eq!(between(0.0, 100.0, 1.08).round(), 108.0);
        assert_eq!(between(0.0, 1000.0, 1.08), 1012.0);
        assert_eq!(between(1000.0, 0.0, 1.08), -12.0);
        assert_eq!(between(10.0, 20.0, 0.5), 15.0);
    }

    #[test]
    fn span_counts_only_its_own_part() {
        assert_eq!(span(0.1, 0.2, 0.6), 0.0);
        assert!((span(0.4, 0.2, 0.6) - 0.5).abs() < 0.001);
        assert_eq!(span(0.9, 0.2, 0.6), 1.0);
    }
}
