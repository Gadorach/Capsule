use super::BurstState;

/// What is left to a team.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeamState {
    /// Energy left; each borg it loses takes its cost.
    pub energy: f32,
    /// Energy it started with.
    pub full_energy: f32,
    /// Whether the team loses once it has no energy left.
    pub has_energy: bool,
    /// Whether only the borgs of the players cost energy.
    pub only_players_cost: bool,
    /// Marked units it can still lose, or nothing when they do not count.
    pub marked_left: Option<u32>,
    /// Row of the tables of damage multipliers.
    pub handicap: usize,
    /// Whether the units the machine plays in the team give and take half of the damage.
    pub halves_machine: bool,
    /// What its hits have gathered.
    pub burst: BurstState,
    /// Whether those who lead its borgs change what its hits gather.
    pub gathers_by_commander: bool,
    /// Rank of the next unit that comes, without those that take the place of another one.
    pub next_rank: usize,
}

impl TeamState {
    /// A team that loses once it has no energy left.
    pub(in crate::battle) fn with_energy(energy: f32) -> Self {
        Self {
            energy,
            full_energy: energy,
            has_energy: true,
            only_players_cost: false,
            marked_left: None,
            handicap: 0,
            halves_machine: false,
            burst: BurstState::default(),
            gathers_by_commander: false,
            next_rank: 0,
        }
    }

    /// Whether the team has lost what it had to keep.
    #[must_use]
    pub fn is_beaten(&self) -> bool {
        self.has_energy && self.energy <= 0.0 || self.marked_left == Some(0)
    }

    /// Takes what a unit of the team was worth.
    pub(in crate::battle) fn lose(&mut self, cost: f32, is_marked: bool) {
        self.energy = (self.energy - cost).max(0.0);
        if is_marked {
            self.marked_left = self.marked_left.map(|left| left.saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_team_is_beaten_without_energy_or_marked_units() {
        let mut team = TeamState::with_energy(100.0);
        team.lose(60.0, true);
        assert!(!team.is_beaten());
        team.lose(60.0, false);
        assert_eq!(team.energy, 0.0);
        assert!(team.is_beaten());

        let mut team = TeamState {
            has_energy: false,
            marked_left: Some(1),
            ..TeamState::with_energy(0.0)
        };
        assert!(!team.is_beaten());
        team.lose(0.0, true);
        assert!(team.is_beaten());
    }
}
