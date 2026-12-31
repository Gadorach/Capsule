use std::time::Duration;

/// Something that is done as soon as it is asked for, but not more often than it can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Shortest time between two times.
    rest: Duration,
    is_asked: bool,
    done_at: Option<Duration>,
}

impl Pace {
    /// Something that nobody has asked for yet.
    pub const fn new(rest: Duration) -> Self {
        Self {
            rest,
            is_asked: false,
            done_at: None,
        }
    }

    /// Asks for it, which counts once however many times it is asked before it is done.
    pub const fn ask(&mut self) {
        self.is_asked = true;
    }

    /// Whether it is to be done now, which does it.
    pub fn take(&mut self, now: Duration) -> bool {
        let has_rested = self
            .done_at
            .is_none_or(|done_at| now.saturating_sub(done_at) >= self.rest);
        let is_due = self.is_asked && has_rested;
        if is_due {
            self.is_asked = false;
            self.done_at = Some(now);
        }
        is_due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_too_often_is_done_once() {
        let (rest, start) = (Duration::from_secs(1), Duration::from_secs(5));
        let mut pace = Pace::new(rest);
        assert!(!pace.take(start));
        pace.ask();
        assert!(pace.take(start) && !pace.take(start));
        pace.ask();
        pace.ask();
        assert!(!pace.take(start + rest / 2));
        assert!(pace.take(start + rest) && !pace.take(start + rest * 2));
    }
}
