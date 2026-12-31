use std::fmt;
use std::time::Duration;

/// Share of the pictures that take less than the slow ones.
const SLOW_RANK: f32 = 0.99;
/// Share of the pictures that take less than the usual ones.
const USUAL_RANK: f32 = 0.5;
const MILLISECONDS: f32 = 1000.0;

/// How long something took, over many pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct TimeSummary {
    /// Half of the pictures took less.
    pub(super) usual: Duration,
    /// One picture in a hundred took more.
    pub(super) slow: Duration,
    /// No picture took more.
    pub(super) worst: Duration,
}

impl TimeSummary {
    /// Summarises times in any order.
    pub(super) fn new(times: impl IntoIterator<Item = Duration>) -> Self {
        let mut times: Vec<_> = times.into_iter().collect();
        times.sort_unstable();
        let Some(&worst) = times.last() else {
            return Self::default();
        };
        let ranked = |rank: f32| times[((times.len() - 1) as f32 * rank).round() as usize];
        Self {
            usual: ranked(USUAL_RANK),
            slow: ranked(SLOW_RANK),
            worst,
        }
    }
}

impl fmt::Display for TimeSummary {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [usual, slow, worst] =
            [self.usual, self.slow, self.worst].map(|time| time.as_secs_f32() * MILLISECONDS);
        write!(formatter, "{usual:.2} / {slow:.2} / {worst:.2} ms")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_ranked() {
        let summary = TimeSummary::new((1..=101).rev().map(Duration::from_millis));
        assert_eq!(summary.usual, Duration::from_millis(51));
        assert_eq!(summary.slow, Duration::from_millis(100));
        assert_eq!(summary.worst, Duration::from_millis(101));
        assert_eq!(summary.to_string(), "51.00 / 100.00 / 101.00 ms");
    }

    #[test]
    fn nothing_takes_no_time() {
        assert_eq!(TimeSummary::new([]), TimeSummary::default());
    }
}
