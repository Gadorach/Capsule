use std::time::Duration;

/// Time after which the ticks that have not come are taken for lost, and sent again.
pub const REPEAT_TIME: Duration = Duration::from_millis(40);

/// How far a computer is told what another one plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GivenTicks {
    /// Ticks the computer has said it had.
    heard: u32,
    /// Ticks it has been sent.
    sent: u32,
    /// What it had at the last look.
    seen: u32,
    /// Since when nothing more has come, although something was sent.
    still_since: Duration,
}

impl GivenTicks {
    /// A computer that is given the first ticks in another way.
    pub fn from_tick(tick: u32) -> Self {
        Self {
            heard: tick,
            sent: tick,
            seen: tick,
            still_since: Duration::ZERO,
        }
    }

    /// Ticks the computer has said it had.
    pub const fn heard(&self) -> u32 {
        self.heard
    }

    /// Ticks it has been sent and that are not known to be lost.
    pub const fn sent(&self) -> u32 {
        self.sent
    }

    /// The computer has some ticks, which it may have said before something else that has come first.
    pub fn hear(&mut self, ticks: u32) {
        self.heard = self.heard.max(ticks);
        self.sent = self.sent.max(self.heard);
    }

    /// The computer is sent the ticks before one of them.
    pub fn send(&mut self, end: u32) {
        self.sent = self.sent.max(end);
    }

    /// Looks at a moment whether what was sent comes, and goes back to what has come when it does not.
    pub fn follow(&mut self, now: Duration) {
        if self.sent == self.heard || self.seen != self.heard {
            (self.seen, self.still_since) = (self.heard, now);
        } else if now.saturating_sub(self.still_since) >= REPEAT_TIME {
            (self.sent, self.still_since) = (self.heard, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_come_is_sent_again() {
        let mut given = GivenTicks::default();
        let mut now = Duration::from_secs(1);
        given.follow(now);
        given.send(5);
        now += REPEAT_TIME / 2;
        given.follow(now);
        assert_eq!((given.heard(), given.sent()), (0, 5));
        given.hear(3);
        now += REPEAT_TIME / 2;
        // Something has come since.
        given.follow(now);
        assert_eq!((given.heard(), given.sent()), (3, 5));
        now += REPEAT_TIME;
        given.follow(now);
        assert_eq!(given.sent(), 3);
        given.send(6);
        given.follow(now + REPEAT_TIME / 2);
        assert_eq!(given.sent(), 6);
        // What was said before comes after.
        given.hear(2);
        assert_eq!(given.heard(), 3);
        given.hear(9);
        assert_eq!((given.heard(), given.sent()), (9, 9));
    }
}
