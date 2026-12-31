use std::time::Instant;

use super::TickOutcome;
use super::tick_clock::TickClock;
use crate::activity::{ActivityError, GameSession};

/// Makes a game go on with the time that passes.
#[derive(Debug, Clone, Copy)]
pub struct SessionPace {
    clock: TickClock,
}

impl SessionPace {
    /// Starts at a moment.
    pub fn new(session: &GameSession, now: Instant) -> Self {
        Self {
            clock: TickClock::new(session.tick_rate(), now),
        }
    }

    /// Runs the ticks up to a moment, `tick` running each of them.
    ///
    /// The time stops while something is being loaded or while a tick is awaited.
    ///
    /// # Errors
    /// Fails when a tick fails, or when what has been loaded cannot be used.
    pub fn advance<Failure: From<ActivityError>>(
        &mut self,
        session: &mut GameSession,
        now: Instant,
        mut tick: impl FnMut(&mut GameSession) -> Result<TickOutcome, Failure>,
    ) -> Result<(), Failure> {
        if !session.arrive()? {
            self.clock.skip_to(now);
            return Ok(());
        }
        self.clock.set_rate(session.tick_rate());
        for _ in 0..self.clock.advance(now) {
            if tick(session)? == TickOutcome::Awaited {
                self.clock.hold();
                break;
            }
            if session.is_loading() {
                break;
            }
        }
        Ok(())
    }

    /// Goes to a moment without counting the time that passed.
    pub const fn skip_to(&mut self, now: Instant) {
        self.clock.skip_to(now);
    }

    /// Share of the next tick that has passed, from 0 to 1.
    pub fn share(&self) -> f32 {
        self.clock.share()
    }
}
