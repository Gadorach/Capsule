use capsule_content::definition::common::DefinitionId;

use crate::battle::{Battle, BattleSound, BattleUnit};
use crate::luck::Draw;
use crate::unit::{UnitId, UnitSound};

/// A unit for which everyone else stands still.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::battle) struct TimeStop {
    pub(in crate::battle) unit: UnitId,
    /// What the unit was when it started, its next borg not keeping it.
    borg: DefinitionId,
    ticks: u32,
}

impl TimeStop {
    /// Whether its unit still fights, as the borg it was.
    fn lasts(&self, units: &[BattleUnit]) -> bool {
        let unit = &units[self.unit.0];
        unit.is_fighting() && unit.profile().id == self.borg
    }
}

impl Battle {
    /// Whether everyone but one unit stands still.
    #[must_use]
    pub const fn time_is_stopped(&self) -> bool {
        self.time_stop.is_some()
    }

    /// Notes what a unit asks, unless the time is stopped already.
    pub(in crate::battle) fn ask_time_stop(&mut self, unit: UnitId, ticks: u32) {
        if !self.time_is_stopped() {
            self.next_time_stops.retain(|asked| asked.unit != unit);
            self.next_time_stops.push(TimeStop {
                unit,
                borg: self.units[unit.0].profile().id.clone(),
                ticks,
            });
        }
    }

    /// Stops the time and lets it go again, for one unit at a time.
    ///
    /// It waits for the end of what makes the whole battle stand still.
    pub(in crate::battle) fn follow_time_stop(&mut self) {
        if self.outcome.is_some() {
            self.time_stop = None;
            self.next_time_stops.clear();
        }
        let units = &self.units;
        self.next_time_stops.retain(|stop| stop.lasts(units));
        if self.stands_still() {
            return;
        }
        if self.time_stop.is_none() && !self.next_time_stops.is_empty() {
            let next = self.chance.index(self.next_time_stops.len());
            let stop = self.next_time_stops.swap_remove(next);
            let rules = &self.rules.definition.time_stop;
            let effect = rules.effect.as_ref().map(|effect| effect.as_str().into());
            self.units[stop.unit.0].ask_effects(effect.into_iter());
            let sound = rules.sound.clone();
            self.sounds.extend(sound.map(|sound| BattleSound {
                unit: Some(stop.unit),
                position: Some(self.units[stop.unit.0].state().position),
                sound: UnitSound::Played {
                    sound,
                    is_near: false,
                },
            }));
            self.time_stop = Some(stop);
        }
        self.time_stop.take_if(|stop| {
            stop.ticks = stop.ticks.saturating_sub(1);
            stop.ticks == 0 || !stop.lasts(&self.units)
        });
        let is_stopped = self.time_is_stopped();
        for unit in &mut self.units {
            unit.learn_time_stop(is_stopped);
        }
    }

    /// Whether a unit stands still because another one has stopped the time.
    pub(in crate::battle) fn is_stopped(&self, unit: UnitId) -> bool {
        self.time_stop.as_ref().is_some_and(|stop| stop.unit != unit)
    }
}
