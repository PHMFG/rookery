const BYTES_PER_PIXEL: u64 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub fn bytes(self) -> u64 {
        u64::from(self.width) * u64::from(self.height) * BYTES_PER_PIXEL
    }

    pub fn fit_in(self, side: u32) -> Self {
        let longest = self.width.max(self.height);
        if longest <= side {
            return self;
        }
        let reduce = |length: u32| {
            let reduced = f64::from(length) * f64::from(side) / f64::from(longest);
            (reduced.round() as u32).max(1)
        };
        Self {
            width: reduce(self.width),
            height: reduce(self.height),
        }
    }

    pub fn with_even_sides(self) -> Self {
        let even = |length: u32| length.next_multiple_of(2);
        Self {
            width: even(self.width),
            height: even(self.height),
        }
    }
}
