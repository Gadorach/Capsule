use std::time::{Duration, Instant};

/// Most ticks run for one picture, so that a slow computer slows the battle down instead of freezing.
const MAXIMUM_TICKS: u32 = 5;

/// Turns the time that passes into ticks of a fixed length.
#[derive(Debug, Clone, Copy)]
pub struct TickClock {
    tick_length: Duration,
    last: Instant,
    /// Time that is not a whole tick yet.
    waiting: Duration,
    /// Whether the last tick could not run, and is still due.
    is_held: bool,
}

impl TickClock {
    /// Starts at a moment.
    pub fn new(tick_rate: u32, now: Instant) -> Self {
        Self {
            tick_length: tick_length(tick_rate),
            last: now,
            waiting: Duration::ZERO,
            is_held: false,
        }
    }

    /// Changes the number of ticks in a second.
    pub fn set_rate(&mut self, tick_rate: u32) {
        self.tick_length = tick_length(tick_rate);
    }

    /// Goes to a moment, and gives the number of ticks to run.
    pub fn advance(&mut self, now: Instant) -> u32 {
        if std::mem::take(&mut self.is_held) {
            self.last = now;
            return 1;
        }
        let longest = self.tick_length * MAXIMUM_TICKS;
        self.waiting = (self.waiting + now.saturating_duration_since(self.last)).min(longest);
        self.last = now;
        let mut ticks = 0;
        while self.waiting >= self.tick_length {
            self.waiting -= self.tick_length;
            ticks += 1;
        }
        ticks
    }

    /// Keeps the last tick for the next time, the ones that were to come at the same time being lost.
    ///
    /// The time stops until it has run, so that a computer that is ahead of the others ends up at their pace.
    pub const fn hold(&mut self) {
        self.is_held = true;
        self.waiting = Duration::ZERO;
    }

    /// Goes to a moment without counting the time that passed.
    pub const fn skip_to(&mut self, now: Instant) {
        self.last = now;
    }

    /// Share of the next tick that has passed, from 0 to 1.
    pub fn share(&self) -> f32 {
        if self.is_held {
            return 1.0;
        }
        self.waiting.div_duration_f32(self.tick_length).min(1.0)
    }
}

fn tick_length(tick_rate: u32) -> Duration {
    Duration::from_secs(1) / tick_rate.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_becomes_ticks() {
        let start = Instant::now();
        let mut clock = TickClock::new(50, start);
        assert_eq!(clock.advance(start + Duration::from_millis(10)), 0);
        assert!((clock.share() - 0.5).abs() < 1e-3);
        assert_eq!(clock.advance(start + Duration::from_millis(45)), 2);
        assert_eq!(clock.advance(start + Duration::from_secs(60)), MAXIMUM_TICKS);
    }

    #[test]
    fn the_time_stops_until_a_tick_that_is_awaited_has_run() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut clock = TickClock::new(50, start);
        assert_eq!(clock.advance(at(45)), 2);
        clock.hold();
        assert_eq!(clock.share(), 1.0);
        assert_eq!(clock.advance(at(1_000)), 1);
        clock.hold();
        assert_eq!(clock.advance(at(1_001)), 1);
        assert_eq!(clock.share(), 0.0);
        assert_eq!(clock.advance(at(1_011)), 0);
        assert_eq!(clock.advance(at(1_021)), 1);
    }

    #[test]
    fn a_pause_does_not_count() {
        let start = Instant::now();
        let mut clock = TickClock::new(50, start);
        clock.skip_to(start + Duration::from_secs(60));
        assert_eq!(clock.advance(start + Duration::from_secs(60)), 0);
    }
}
