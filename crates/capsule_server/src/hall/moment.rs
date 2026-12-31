use std::time::{Duration, Instant};

use jiff::ZonedDateTime;

/// A moment of the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    /// Time since the server runs, which nothing turns back.
    pub now: Duration,
    /// What the clocks tell.
    pub clock: ZonedDateTime,
}

impl Moment {
    /// This very moment, for a server that runs since another one.
    #[must_use]
    pub fn since(started_at: Instant) -> Self {
        Self {
            now: started_at.elapsed(),
            clock: ZonedDateTime::now(),
        }
    }

    /// Seconds since 1970.
    #[must_use]
    pub fn seconds(&self) -> u64 {
        u64::try_from(self.clock.timestamp().as_second()).unwrap_or_default()
    }

    /// Seconds left before another moment, which are none once it is over.
    #[must_use]
    pub fn seconds_before(&self, other: &ZonedDateTime) -> u32 {
        let left = other.timestamp().as_second() - self.clock.timestamp().as_second();
        u32::try_from(left.max(0)).unwrap_or(u32::MAX)
    }
}
