#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

pub mod duration {
    use std::time::Duration;

    pub const BEAT: Duration = Duration::from_micros(33_333);
    pub const TEXT: Duration = Duration::from_millis(200);
    pub const RESPONSE: Duration = Duration::from_millis(333);
    pub const SLIDE: Duration = Duration::from_millis(400);
    pub const SWAP: Duration = Duration::from_millis(467);
    pub const NOTICE: Duration = Duration::from_millis(467);
    pub const CONTENT: Duration = Duration::from_millis(833);
    pub const CROSSING: Duration = Duration::from_millis(1200);
    pub const BRAND: Duration = Duration::from_millis(2133);
    pub const WAIT: Duration = Duration::from_millis(2800);
}

pub mod curve {
    use super::Curve;

    pub const S: Curve = new(0.5, 0.0, 0.35, 1.0);
    pub const EASE_OUT: Curve = new(0.2, 0.7, 0.3, 1.0);
    pub const EASE_IN: Curve = new(0.8, 0.0, 0.9, 0.2);
    pub const SPRING: Curve = new(0.3, 0.3, 0.3, 1.4);
    pub const SPRING_SHORT: Curve = new(0.3, 0.3, 0.3, 1.2);

    const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Curve {
        Curve { x1, y1, x2, y2 }
    }
}
