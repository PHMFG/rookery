use gpui::{Bounds, Pixels, Window, fill, point, size};
use rookery_tokens::Color;

use crate::appearance::to_hsla;

const SIDE: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    rows: [u8; SIDE],
}

impl Glyph {
    pub const TOWER: Self = Self::new([0b10101, 0b11111, 0b01110, 0b01110, 0b11111]);

    pub const fn new(rows: [u8; SIDE]) -> Self {
        Self { rows }
    }

    pub(crate) fn filled(self) -> impl Iterator<Item = (usize, usize)> {
        (0..SIDE)
            .flat_map(|row| (0..SIDE).map(move |column| (column, row)))
            .filter(move |(column, row)| self.rows[*row] >> (SIDE - 1 - column) & 1 == 1)
    }

    pub(crate) fn paint(self, area: Bounds<Pixels>, color: Color, window: &mut Window) {
        let block = area.size.width / SIDE as f32;
        for (column, row) in self.filled() {
            let origin = area.origin + point(block * column as f32, block * row as f32);
            window.paint_quad(fill(
                Bounds::new(origin, size(block, block)),
                to_hsla(color),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_bit_is_the_left_column() {
        let glyph = Glyph::new([0b10000, 0, 0, 0, 0b00001]);
        assert_eq!(glyph.filled().collect::<Vec<_>>(), [(0, 0), (4, 4)]);
    }
}
