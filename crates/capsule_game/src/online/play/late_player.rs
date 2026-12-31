/// Somebody who comes into a game that goes on, and who plays again what the others have played.
#[derive(Debug, Clone, Copy)]
pub(super) struct LatePlayer {
    /// The tick the player goes on from.
    first: u32,
    /// Whether everything that was played before has come.
    is_told: bool,
    /// Whether the player has asked to play with the others.
    has_arrived: bool,
}

impl LatePlayer {
    /// Goes on from a tick.
    pub(super) const fn new(first: u32) -> Self {
        Self {
            first,
            is_told: false,
            has_arrived: false,
        }
    }

    /// Everything that was played before has come.
    pub(super) const fn hear_all(&mut self) {
        self.is_told = true;
    }

    /// Whether it is time to ask to play with the others, which is told once, `known` ticks being left to play again.
    pub(super) const fn arrives(&mut self, known: u32) -> bool {
        /// Ticks that are few enough for the player to have played them again before the others wait.
        const SHORT_REST: u32 = 30;
        if self.has_arrived || !self.is_told || known > SHORT_REST {
            return false;
        }
        self.has_arrived = true;
        true
    }

    /// Share of what was played before that has been played again at a tick, from 0 to 1.
    pub(super) fn progress(self, tick: u32, known: u32) -> f32 {
        let played = tick.saturating_sub(self.first);
        if !self.is_told || played == 0 {
            return 0.0;
        }
        played as f32 / played.saturating_add(known) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_comes_late_plays_once_they_know_what_the_others_do() {
        let mut late = LatePlayer::new(100);
        assert!(!late.arrives(0));
        assert_eq!(late.progress(150, 50), 0.0);
        late.hear_all();
        assert_eq!(late.progress(100, 50), 0.0);
        assert_eq!(late.progress(150, 150), 0.25);
        assert!(!late.arrives(1000));
        assert!(late.arrives(10));
        assert!(!late.arrives(0), "it is asked once");
        assert_eq!(late.progress(300, 0), 1.0);
    }
}
