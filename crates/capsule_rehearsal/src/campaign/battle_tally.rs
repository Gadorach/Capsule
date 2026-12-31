use std::ops::AddAssign;

/// How many battles went one way and the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleTally {
    /// Battles for the player.
    pub wins: u32,
    /// Battles for the other side.
    pub losses: u32,
}

impl BattleTally {
    /// A battle alone.
    pub(super) fn of(is_won: bool) -> Self {
        Self {
            wins: u32::from(is_won),
            losses: u32::from(!is_won),
        }
    }

    /// Battles of both kinds.
    pub const fn count(self) -> u32 {
        self.wins + self.losses
    }
}

impl AddAssign for BattleTally {
    fn add_assign(&mut self, other: Self) {
        self.wins += other.wins;
        self.losses += other.losses;
    }
}
