use std::time::Duration;

/// Shortest delay, which leaves time for what is played to reach the relay and to be read.
const SHORTEST: u32 = 2;
/// Longest delay, after which the game waits rather than answer later.
const LONGEST: u32 = 15;
/// Time added to the way from one computer to another, since no message takes the same as the one before.
const MARGIN: Duration = Duration::from_millis(20);
/// Share of the way that is added too, since the time of what goes far away changes more.
const MARGIN_SHARE: u32 = 4;

/// The number of ticks between what a player does and the tick it is played at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct InputDelay(u32);

impl InputDelay {
    /// The delay of computers whose messages take a time to go from one to another.
    #[must_use]
    pub fn new(trip: Duration, tick_rate: u32) -> Self {
        let tick = Duration::from_secs(1) / tick_rate.max(1);
        let ticks = trip
            .saturating_add(trip / MARGIN_SHARE)
            .saturating_add(MARGIN)
            .as_nanos()
            .div_ceil(tick.as_nanos());
        let ticks = u32::try_from(ticks).unwrap_or(LONGEST);
        Self(ticks.clamp(SHORTEST, LONGEST))
    }

    /// The number of ticks.
    #[must_use]
    pub const fn ticks(self) -> u32 {
        self.0
    }

    /// The delay that is some ticks longer, or the longest one.
    pub(super) fn longer(self, ticks: u32) -> Self {
        Self(self.0.saturating_add(ticks).min(LONGEST))
    }

    /// The delay that is some ticks shorter, or the shortest one.
    pub(super) fn shorter(self, ticks: u32) -> Self {
        Self(self.0.saturating_sub(ticks).max(SHORTEST))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_delay_follows_the_distance() {
        let ticks = |trip| InputDelay::new(Duration::from_millis(trip), 60).ticks();
        assert_eq!([0, 40, 100, 10_000].map(ticks), [2, 5, 9, 15]);
        assert_eq!(InputDelay::new(Duration::MAX, 0).ticks(), 15);
    }
}
