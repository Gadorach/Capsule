use std::ops::Range;

/// The places letters cover, much finer than the picture they make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LetterMask {
    width: usize,
    covered: Vec<bool>,
}

impl LetterMask {
    pub(super) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            covered: vec![false; width * height],
        }
    }

    /// Covers a place, those outside being left aside.
    pub(super) fn cover(&mut self, x: usize, y: usize) {
        if x < self.width
            && let Some(place) = self.covered.get_mut(y * self.width + x)
        {
            *place = true;
        }
    }

    /// Whether a place is covered, those outside never being.
    pub(super) fn is_covered(&self, x: i64, y: i64) -> bool {
        let place = usize::try_from(x).ok().zip(usize::try_from(y).ok());
        place.is_some_and(|(x, y)| x < self.width && self.covered.get(y * self.width + x) == Some(&true))
    }

    /// The same places, with those that are near enough.
    pub(super) fn widened(&self, radius: f32) -> Self {
        let reach = radius.max(0.0) as usize;
        if reach == 0 || self.width == 0 {
            return self.clone();
        }
        let rows: Vec<_> = self.covered.chunks(self.width).map(runs).collect();
        let beside: Vec<_> = (0..=reach)
            .map(|away| (radius * radius - (away * away) as f32).sqrt() as usize)
            .collect();
        let mut covered = Vec::with_capacity(self.covered.len());
        // How many more places than before reach each place of the row.
        let mut changes = vec![0_i32; self.width + 1];
        for y in 0..rows.len() {
            changes.fill(0);
            let first = y.saturating_sub(reach);
            for (row, runs) in rows.iter().enumerate().take(y + reach + 1).skip(first) {
                let beside = beside[row.abs_diff(y)];
                for run in runs {
                    changes[run.start.saturating_sub(beside)] += 1;
                    changes[(run.end + beside).min(self.width)] -= 1;
                }
            }
            covered.extend(changes[..self.width].iter().scan(0, |count, change| {
                *count += change;
                Some(*count > 0)
            }));
        }
        Self {
            width: self.width,
            covered,
        }
    }
}

/// Where the covered places of a row follow each other.
fn runs(row: &[bool]) -> Vec<Range<usize>> {
    let mut start = 0;
    let runs = row.chunk_by(|place, next| place == next).filter_map(|places| {
        let run = start..start + places.len();
        start = run.end;
        places[0].then_some(run)
    });
    runs.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_near_enough_is_covered() {
        const SIDE: usize = 24;
        const RADIUS: f32 = 4.6;
        let mut mask = LetterMask::new(SIDE, SIDE);
        let places = [(0, 0), (1, 0), (5, 9), (6, 9), (20, 11), (23, 23), (12, 22)];
        for (x, y) in places {
            mask.cover(x, y);
        }
        let wide = mask.widened(RADIUS);
        for (x, y) in (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y))) {
            let is_near = places.iter().any(|&(other_x, other_y)| {
                let away = x.abs_diff(other_x).pow(2) + y.abs_diff(other_y).pow(2);
                away as f32 <= RADIUS * RADIUS
            });
            assert_eq!(wide.is_covered(x as i64, y as i64), is_near, "{x} {y}");
        }
    }

    #[test]
    fn a_place_becomes_a_disc() {
        let mut mask = LetterMask::new(9, 9);
        mask.cover(4, 4);
        let wide = mask.widened(2.0);
        let row = |y| (0..9).filter(|&x| wide.is_covered(x, y)).collect::<Vec<_>>();
        assert_eq!(row(1), Vec::<i64>::new());
        assert_eq!(row(2), [4]);
        assert_eq!(row(3), [3, 4, 5]);
        assert_eq!(row(4), [2, 3, 4, 5, 6]);
        assert_eq!(row(6), [4]);
        assert!(!wide.is_covered(-1, 4));
        assert_eq!(mask.widened(0.0), mask);
    }
}
