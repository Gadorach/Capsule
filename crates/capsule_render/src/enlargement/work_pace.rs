use std::time::Duration;

/// How long the graphics card should work on the pictures without drawing what the player sees.
const WANTED: Duration = Duration::from_millis(2);
/// How far from it the work can be before its pace changes.
const LEEWAY: u32 = 2;
/// Groups of pixels sent at once at first, and at least.
const FEWEST_GROUPS: u32 = 64;
/// Most groups of pixels sent at once.
const MOST_GROUPS: u32 = 1 << 16;

/// How much of the work is sent at once, in groups of pixels that go through a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WorkPace(u32);

impl Default for WorkPace {
    fn default() -> Self {
        Self(FEWEST_GROUPS)
    }
}

impl WorkPace {
    /// Number of steps to send now, one at least, from the groups of pixels of each of those that are left.
    pub(super) fn steps(self, left: impl IntoIterator<Item = u32>) -> usize {
        let mut sent = 0;
        let fitting = left.into_iter().take_while(|groups| {
            sent += groups;
            sent <= self.0
        });
        fitting.count().max(1)
    }

    /// Sends more at once, or less, after the time the last groups of pixels have taken.
    pub(super) fn learn(&mut self, groups: u32, taken: Duration) {
        // A small piece of work does not tell how long a large one would take.
        let is_full = groups * LEEWAY >= self.0;
        if is_full && taken * LEEWAY < WANTED {
            self.0 = (self.0 * 2).min(MOST_GROUPS);
        } else if taken > WANTED * LEEWAY {
            self.0 = (self.0 / 2).max(FEWEST_GROUPS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_micros(500);

    #[test]
    fn the_work_is_cut_as_the_graphics_card_needs() {
        let mut pace = WorkPace::default();
        assert_eq!(pace.steps([30; 9]), 2);
        for groups in [64, 128, 256] {
            pace.learn(groups, SHORT);
        }
        assert_eq!(pace.steps([30; 99]), 17);
        pace.learn(512, Duration::from_millis(3));
        assert_eq!(pace.steps([30; 99]), 17);
        pace.learn(512, Duration::from_millis(9));
        assert_eq!(pace.steps([30; 99]), 8);
        for _ in 0..5 {
            pace.learn(512, Duration::from_millis(50));
        }
        assert_eq!(pace, WorkPace::default());
    }

    #[test]
    fn small_pictures_do_not_prepare_for_large_ones() {
        let mut pace = WorkPace::default();
        for _ in 0..20 {
            pace.learn(8, SHORT);
        }
        assert_eq!(pace, WorkPace::default());
    }

    #[test]
    fn a_step_is_always_sent() {
        assert_eq!(WorkPace::default().steps([1000, 1000]), 1);
    }
}
