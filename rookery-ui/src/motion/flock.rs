use std::f32::consts::TAU;

pub(crate) const BIRDS: usize = 150;

const GOLDEN_ANGLE: f32 = 0.618_034;
const BREATH: f32 = 0.06;
const LAG: f32 = 0.09;

fn step(lap: f32) -> f32 {
    TAU * (lap + BREATH * (2.0 * TAU * lap).sin())
}

fn center(lap: f32) -> (f32, f32) {
    let angle = step(lap);
    (0.46 * angle.sin(), 0.30 * (2.0 * angle + 0.6).sin())
}

pub(crate) fn jitter(bird: usize) -> f32 {
    (bird as f32 * GOLDEN_ANGLE).fract()
}

pub(crate) fn bird(bird: usize, lap: f32, opening: f32) -> (f32, f32) {
    let far = ((bird as f32 + 0.5) / BIRDS as f32).sqrt();
    let (x, y) = center(lap - LAG * far * jitter(bird * 7 + 3));
    let angle = step(lap);
    let rotation = TAU * bird as f32 * GOLDEN_ANGLE + angle;
    let squeeze = 0.30 + 0.08 * (2.0 * angle).sin();
    let radius = far * (squeeze + opening * 2.2);
    let flattened = 0.75 + 0.2 * (angle + 1.0).cos();
    (
        x * (1.0 - opening) + radius * rotation.cos(),
        y * (1.0 - opening) + radius * rotation.sin() * flattened,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far((ax, ay): (f32, f32), (bx, by): (f32, f32)) -> f32 {
        (ax - bx).hypot(ay - by)
    }

    #[test]
    fn the_lap_ends_where_it_started() {
        for number in 0..BIRDS {
            assert!(far(bird(number, 0.0, 0.0), bird(number, 1.0, 0.0)) < 0.001);
        }
    }

    #[test]
    fn flock_flies_together_and_inside_the_card() {
        for part in 0..84 {
            let lap = part as f32 / 84.0;
            for number in 0..BIRDS {
                let (x, y) = bird(number, lap, 0.0);
                assert!(x.abs() < 0.95 && y.abs() < 0.95, "{number} at {lap}");
            }
        }
    }

    #[test]
    fn speeds_up_and_slows_down_twice_without_stopping() {
        let speeds: Vec<f32> = (0..84)
            .map(|part| step((part + 1) as f32 / 84.0) - step(part as f32 / 84.0))
            .collect();
        assert!(speeds.iter().all(|speed| *speed > 0.0));
        let peaks = (0..84)
            .filter(|part| {
                let at = |index: usize| speeds[index % 84];
                at(*part) > at(part + 83) && at(*part) >= at(part + 1)
            })
            .count();
        assert_eq!(peaks, 2);
    }

    #[test]
    fn at_the_end_the_flock_opens_up() {
        let average = |opening| {
            (0..BIRDS)
                .map(|number| far(bird(number, 0.3, opening), (0.0, 0.0)))
                .sum::<f32>()
                / BIRDS as f32
        };
        assert!(average(1.0) > 2.0 * average(0.0));
    }
}
