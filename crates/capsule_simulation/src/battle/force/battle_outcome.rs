use std::collections::BTreeMap;

use super::TeamState;

/// How a battle ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleOutcome {
    /// A team wins.
    Won(usize),
    /// Nobody wins.
    Draw,
}

impl BattleOutcome {
    /// The end of the battle once some teams are beaten, `late` being the one that loses because the time is over.
    pub(in crate::battle) fn of(teams: &BTreeMap<usize, TeamState>, late: Option<usize>) -> Option<Self> {
        let is_beaten = |team: usize, state: &TeamState| state.is_beaten() || late == Some(team);
        let mut others = teams
            .iter()
            .filter(|&(&team, state)| !is_beaten(team, state))
            .map(|(&team, _)| team);
        match (others.next(), others.next()) {
            _ if teams.len() < 2 => None,
            (Some(winner), None) => Some(Self::Won(winner)),
            (None, _) => Some(Self::Draw),
            (Some(_), Some(_)) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teams(energies: &[f32]) -> BTreeMap<usize, TeamState> {
        let states = energies.iter().map(|&energy| TeamState::with_energy(energy));
        states.enumerate().collect()
    }

    #[test]
    fn the_last_team_wins() {
        assert_eq!(BattleOutcome::of(&teams(&[10.0]), None), None);
        assert_eq!(BattleOutcome::of(&teams(&[10.0, 10.0]), None), None);
        assert_eq!(
            BattleOutcome::of(&teams(&[10.0, 0.0]), None),
            Some(BattleOutcome::Won(0))
        );
        assert_eq!(
            BattleOutcome::of(&teams(&[0.0, 0.0]), None),
            Some(BattleOutcome::Draw)
        );
        assert_eq!(
            BattleOutcome::of(&teams(&[10.0, 10.0]), Some(0)),
            Some(BattleOutcome::Won(1))
        );
    }
}
