use std::collections::BTreeMap;

use crate::battle::{Battle, BattleEvent};

impl Battle {
    /// Adds what the hits of a tick give to each team.
    pub(in crate::battle) fn gather(&mut self, gains: &BTreeMap<usize, f32>) {
        let commander_gains = &self.rules.definition.burst.commander_gains;
        for (number, &gain) in gains.iter().filter(|&(_, &gain)| gain > 0.0) {
            let Some(team) = self.teams.get_mut(number) else {
                continue;
            };
            let factor = if team.gathers_by_commander {
                let commanders = self
                    .units
                    .iter()
                    .filter(|unit| unit.state().team == *number && unit.is_fighting())
                    .filter_map(|unit| unit.spawn().commander.as_ref());
                commanders
                    .filter_map(|commander| commander_gains.get(commander))
                    .copied()
                    .reduce(f32::max)
            } else {
                None
            };
            let gain = factor.map_or(gain, |factor| (gain * factor).floor().max(1.0));
            team.burst.gather(gain);
        }
    }

    /// Lets the bursts of the teams pass, and starts the ones their units ask for together.
    pub(in crate::battle) fn follow_bursts(&mut self, is_played: bool) {
        for number in self.teams.keys().copied().collect::<Vec<_>>() {
            // The burst of the unit that stops the time goes on.
            let stop = self.time_stop.as_ref();
            let is_stopped = stop.is_some_and(|stop| self.units[stop.unit.0].state().team != number);
            let team = self.teams.get_mut(&number);
            if team.is_some_and(|team| is_played && !is_stopped && team.burst.advance()) {
                self.set_bursting(number, false);
            }
            let callers = self.callers(number);
            if !callers.is_empty() && self.can_burst(number, callers.len()) {
                self.events.push(BattleEvent::Burst { team: number });
                if !self.bring_together(&callers) {
                    self.start_burst(number);
                }
            }
            let Some(team) = self.teams.get(&number) else {
                continue;
            };
            for unit in &mut self.units {
                if unit.state().team == number {
                    unit.follow_burst(&team.burst);
                }
            }
        }
    }

    /// The units of a team that ask for its burst.
    fn callers(&self, team: usize) -> Vec<usize> {
        let units = self.units.iter().enumerate();
        units
            .filter(|(_, unit)| unit.state().team == team && unit.calls_burst())
            .map(|(index, _)| index)
            .collect()
    }

    /// Whether some calls are enough for the burst of a team.
    fn can_burst(&self, number: usize, calls: usize) -> bool {
        let members =
            self.units.iter().zip(&self.slots).filter(|(unit, slot)| {
                unit.state().team == number && (!unit.state().is_gone || slot.is_taken())
            });
        let needed = self.rules.definition.burst.callers.min(members.count()).max(1);
        let is_ready = self.teams.get(&number).is_some_and(|team| team.burst.is_ready());
        is_ready && calls >= needed && !self.has_meeting(number)
    }

    fn start_burst(&mut self, number: usize) {
        let ticks = self.rules.definition.burst.ticks;
        if let Some(team) = self.teams.get_mut(&number) {
            team.burst.start(ticks);
        }
        self.set_bursting(number, true);
        self.show_burst(number);
    }

    /// Lets the units of a team burst, or no more.
    fn set_bursting(&mut self, team: usize, is_bursting: bool) {
        for unit in &mut self.units {
            if unit.state().team == team && (unit.is_fighting() || !is_bursting) {
                unit.set_bursting(is_bursting);
            }
        }
    }
}
