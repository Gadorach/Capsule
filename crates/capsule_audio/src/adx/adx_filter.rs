use std::f64::consts::{SQRT_2, TAU};

/// Number of bits after the point in the coefficients.
const FRACTION_BITS: u32 = 12;
const ONE: f64 = (1 << FRACTION_BITS) as f64;

/// How much a sample depends on the two before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AdxFilter {
    last: i32,
    before_last: i32,
}

impl AdxFilter {
    /// The filter that goes with the frequency under which the encoder has removed everything.
    pub(super) fn new(cutoff: u16, rate: u32) -> Self {
        let slope = SQRT_2 - (TAU * f64::from(cutoff) / f64::from(rate)).cos();
        let width = SQRT_2 - 1.0;
        let pole = (slope - ((slope + width) * (slope - width)).sqrt()) / width;
        Self {
            last: (2.0 * pole * ONE) as i32,
            before_last: (-pole * pole * ONE) as i32,
        }
    }

    /// What the samples before make the next one.
    pub(super) const fn predict(self, history: [i32; 2]) -> i32 {
        (self.last * history[0] + self.before_last * history[1]) >> FRACTION_BITS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_files_have_the_usual_filter() {
        assert_eq!(
            AdxFilter::new(500, 44_100),
            AdxFilter {
                last: 7334,
                before_last: -3283
            }
        );
    }
}
