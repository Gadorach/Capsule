use std::collections::BTreeMap;

use crate::message::StateDigest;
use crate::room::RoomPlace;

/// Most states kept, since the others are never that late.
const KEPT_STATES: usize = 64;

/// Compares the states that the games of the computers go through.
#[derive(Debug, Clone, Default)]
pub struct DigestWatch {
    own: BTreeMap<u32, u64>,
    /// The states of the others that the computer has not reached yet.
    ahead: BTreeMap<(u32, RoomPlace), u64>,
}

/// The games of two computers are not the same any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the games of two computers are not the same after {tick} ticks")]
pub struct StatesDiffer {
    /// Ticks after which it has been seen.
    pub tick: u32,
}

impl DigestWatch {
    /// Adds a state of the computer.
    ///
    /// # Errors
    /// Fails when somebody has not had the same.
    pub fn tell(&mut self, state: StateDigest) -> Result<(), StatesDiffer> {
        let StateDigest { tick, digest } = state;
        self.own.insert(tick, digest);
        if self.own.len() > KEPT_STATES {
            self.own.pop_first();
        }
        let later = self.ahead.split_off(&(tick.saturating_add(1), RoomPlace::HOST));
        let reached = std::mem::replace(&mut self.ahead, later);
        let differs = |((theirs, _), other): ((u32, RoomPlace), u64)| theirs == tick && other != digest;
        if reached.into_iter().any(differs) {
            return Err(StatesDiffer { tick });
        }
        Ok(())
    }

    /// Adds a state of another computer.
    ///
    /// # Errors
    /// Fails when the computer has not had the same.
    pub fn hear(&mut self, place: RoomPlace, state: StateDigest) -> Result<(), StatesDiffer> {
        let StateDigest { tick, digest } = state;
        match self.own.get(&tick) {
            Some(own) if *own != digest => return Err(StatesDiffer { tick }),
            Some(_) => {}
            None if self.ahead.len() < KEPT_STATES => {
                self.ahead.insert((tick, place), digest);
            }
            None => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn state(tick: u32, digest: u64) -> StateDigest {
        StateDigest { tick, digest }
    }

    #[test]
    fn a_difference_is_seen_whoever_is_ahead() {
        let mut watch = DigestWatch::default();
        watch.tell(state(60, 1)).expect("the same");
        watch.hear(RoomPlace::HOST, state(60, 1)).expect("the same");
        assert_eq!(
            watch.hear(RoomPlace::HOST, state(60, 2)),
            Err(StatesDiffer { tick: 60 })
        );
        watch.hear(RoomPlace::HOST, state(120, 5)).expect("not known yet");
        assert_eq!(watch.clone().tell(state(120, 6)), Err(StatesDiffer { tick: 120 }));
        watch.tell(state(120, 5)).expect("the same");
        assert!(watch.ahead.is_empty());
    }

    #[test]
    fn nobody_can_fill_the_memory() {
        let mut watch = DigestWatch::default();
        for tick in 0..KEPT_STATES as u32 * 2 {
            watch.hear(RoomPlace::HOST, state(tick, 0)).expect("room");
        }
        assert_eq!(watch.ahead.len(), KEPT_STATES);
        for tick in 0..KEPT_STATES as u32 * 2 {
            watch.tell(state(tick, 0)).expect("the same");
        }
        assert_eq!(watch.own.len(), KEPT_STATES);
    }
}
