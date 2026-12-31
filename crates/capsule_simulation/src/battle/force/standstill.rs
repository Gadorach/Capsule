use capsule_content::definition::ShowStep;

use crate::unit::UnitId;

/// Why nothing moves in a battle for a moment, except those who show what they do.
#[derive(Debug, Clone)]
pub(in crate::battle) enum Standstill {
    /// Two units become one, and only they move.
    Fusion([UnitId; 2]),
    /// A team shows its burst, and nobody moves.
    Burst(BurstShow),
}

impl Standstill {
    /// Whether a unit moves meanwhile.
    pub(in crate::battle) fn lets_move(&self, unit: UnitId) -> bool {
        match self {
            Self::Fusion(units) => units.contains(&unit),
            Self::Burst(_) => false,
        }
    }
}

/// What a team shows of its burst.
#[derive(Debug, Clone)]
pub(in crate::battle) struct BurstShow {
    /// The team.
    pub(in crate::battle) team: usize,
    /// The steps that have not started yet.
    steps: std::vec::IntoIter<ShowStep>,
    /// Ticks left of the last one that has.
    ticks_left: u32,
}

impl BurstShow {
    /// Shows some steps, one after the other.
    pub(in crate::battle) fn new(team: usize, steps: Vec<ShowStep>) -> Self {
        Self {
            team,
            steps: steps.into_iter(),
            ticks_left: 0,
        }
    }

    /// Whether everything has been shown.
    pub(in crate::battle) fn is_over(&self) -> bool {
        self.ticks_left == 0 && self.steps.as_slice().is_empty()
    }

    /// Lets a tick pass, and gives the steps that start in it.
    pub(in crate::battle) fn advance(&mut self) -> Vec<ShowStep> {
        let mut started = Vec::new();
        while self.ticks_left == 0
            && let Some(step) = self.steps.next()
        {
            self.ticks_left = step.ticks;
            started.push(step);
        }
        self.ticks_left = self.ticks_left.saturating_sub(1);
        started
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_of_a_show_starts_after_the_previous_one() {
        let step = |ticks| ShowStep {
            ticks,
            needs_player: false,
            camera: None,
            sound: None,
            effects: Vec::new(),
        };
        let mut show = BurstShow::new(1, vec![step(1), step(0), step(3), step(2)]);
        let mut started: Vec<Vec<u32>> = Vec::new();
        while !show.is_over() {
            started.push(show.advance().iter().map(|step| step.ticks).collect());
        }
        assert_eq!(started, [vec![1], vec![0, 3], vec![], vec![], vec![2], vec![]]);
    }

    #[test]
    fn only_the_units_that_become_one_move() {
        let fusion = Standstill::Fusion([UnitId(0), UnitId(2)]);
        assert!(fusion.lets_move(UnitId(2)) && !fusion.lets_move(UnitId(1)));
        assert!(!Standstill::Burst(BurstShow::new(0, Vec::new())).lets_move(UnitId(0)));
    }
}
