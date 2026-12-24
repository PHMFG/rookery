use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GridCell {
    pub column: usize,
    pub row: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Band {
    pub column: usize,
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
}

#[cfg(test)]
fn merge_cells((columns, rows): (usize, usize), lit: impl Fn(GridCell) -> bool) -> Vec<Band> {
    merge_cells_within(0..columns, 0..rows, lit)
}

pub(crate) fn merge_cells_within(
    columns: Range<usize>,
    rows: Range<usize>,
    lit: impl Fn(GridCell) -> bool,
) -> Vec<Band> {
    if columns.is_empty() || rows.is_empty() {
        return Vec::new();
    }
    let mut ready = Vec::new();
    let mut open_bands: Vec<Band> = Vec::new();
    for row in rows {
        let mut still_open = Vec::with_capacity(open_bands.len());
        let mut above = open_bands.into_iter().peekable();
        for span in runs(columns.clone(), row, &lit) {
            while let Some(previous) = above.next_if(|band| band.column < span.column) {
                ready.push(previous);
            }
            let continues =
                above.next_if(|band| band.column == span.column && band.columns == span.columns);
            still_open.push(match continues {
                Some(band) => Band {
                    rows: band.rows + 1,
                    ..band
                },
                None => span,
            });
        }
        ready.extend(above);
        open_bands = still_open;
    }
    ready.extend(open_bands);
    ready
}

fn runs(
    columns: Range<usize>,
    row: usize,
    lit: &impl Fn(GridCell) -> bool,
) -> impl Iterator<Item = Band> {
    let mut column = columns.start;
    let end = columns.end;
    std::iter::from_fn(move || {
        while column < end && !lit(GridCell { column, row }) {
            column += 1;
        }
        let start = column;
        while column < end && lit(GridCell { column, row }) {
            column += 1;
        }
        (column > start).then(|| Band {
            column: start,
            row,
            columns: column - start,
            rows: 1,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(bands: &[Band], cell: GridCell) -> usize {
        bands
            .iter()
            .filter(|band| {
                (band.column..band.column + band.columns).contains(&cell.column)
                    && (band.row..band.row + band.rows).contains(&cell.row)
            })
            .count()
    }

    #[test]
    fn a_full_area_becomes_a_single_rectangle() {
        assert_eq!(
            merge_cells((320, 200), |_| true),
            [Band {
                column: 0,
                row: 0,
                columns: 320,
                rows: 200
            }]
        );
        assert!(merge_cells((320, 200), |_| false).is_empty());
    }

    #[test]
    fn each_lit_cell_is_covered_only_once() {
        let drawings: [fn(GridCell) -> bool; 4] = [
            |cell| (cell.column + cell.row).is_multiple_of(2),
            |cell| cell.column * 3 > cell.row * 2 && cell.column != 5,
            |cell| cell.row == 3 || cell.column == 4,
            |cell| (cell.column * 7 + cell.row * 5) % 11 < 6,
        ];
        for lit in drawings {
            let bands = merge_cells((13, 9), lit);
            for row in 0..9 {
                for column in 0..13 {
                    let cell = GridCell { column, row };
                    assert_eq!(coverage(&bands, cell), usize::from(lit(cell)));
                }
            }
        }
    }

    #[test]
    fn half_a_plain_area_does_not_multiply_the_rectangles() {
        let bands = merge_cells((320, 200), |cell| cell.row < 100);
        assert_eq!(bands.len(), 1);
    }
}
