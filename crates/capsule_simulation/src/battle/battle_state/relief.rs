use capsule_content::definition::ExchangeDefinition;

use super::Battle;
use crate::battle::force::{NextBorg, ReplacedUnit, UnitSlot};
use crate::battle::{
    BattleError, BattleEvent, BattleOutcome, BattleSound, BattleUnit, LastBlow, StartPlace, UnitSpawn,
};
use crate::unit::{FallenUnit, UnitId};

/// Number of the way the borgs that take the place of another one appear.
const NEXT_ARRIVAL: u32 = 0;
/// Joint the body of every borg hangs from.
const BODY_JOINT: usize = 1;

/// How the borgs that are beaten are replaced.
impl Battle {
    /// Lets the other units know that one has just been defeated.
    fn show_fall(&mut self, id: UnitId) {
        let unit = &self.units[id.0];
        let fallen = FallenUnit {
            place: unit.pose().joint(Some(BODY_JOINT)).translation.into(),
            scale: unit.state().size,
        };
        for other in self.units.iter_mut().filter(|other| other.is_fighting()) {
            other.see_fall(fallen);
        }
    }

    pub(super) fn count_defeats(&mut self) {
        self.defeat_riders();
        let force = &self.rules.definition.force;
        let mut losses = Vec::new();
        for (index, (unit, slot)) in self.units.iter_mut().zip(&mut self.slots).enumerate() {
            if !unit.is_newly_defeated() {
                continue;
            }
            slot.return_ticks = Some(force.return_ticks);
            let spawn = unit.spawn();
            // The hit that defeats such a unit takes no hit points, and its team loses no energy.
            let (cost, is_hollow) = (unit.cost(), unit.is_hollow());
            let (unit, by) = (UnitId(index), unit.state().hit.as_ref().map(|hit| hit.attacker));
            losses.push((unit, by, cost));
            self.events.push(BattleEvent::Defeated { unit, by, cost });
            if let Some(team) = self.teams.get_mut(&spawn.team) {
                let is_free = is_hollow || team.only_players_cost && spawn.mind.is_some();
                let cost = if is_free { 0.0 } else { cost };
                team.lose(cost, slot.is_marked);
                if team.is_beaten() && self.outcome.is_none() {
                    let blow = LastBlow {
                        victim: unit,
                        striker: by,
                    };
                    self.last_blow.get_or_insert(blow);
                }
            }
        }
        for (unit, by, cost) in losses {
            self.show_fall(unit);
            self.count_loss(unit, by, cost);
        }
    }

    /// Lets the time pass and looks for a winner.
    pub(super) fn decide(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        let is_running = self.is_played && !self.stands_still() && !self.time_is_stopped();
        if let Some(clock) = self.clock.as_mut().filter(|_| is_running) {
            clock.ticks = clock.ticks.saturating_sub(1);
        }
        let late = self.clock.filter(|clock| clock.ticks == 0);
        let loser = late.and_then(|clock| clock.loser);
        self.outcome =
            BattleOutcome::of(&self.teams, loser).or_else(|| late.is_some().then_some(BattleOutcome::Draw));
    }

    /// Lets the player of a unit choose the borg that comes next in its squad, and gives the sound of a choice.
    pub(super) fn follow_choice(
        exchange: &ExchangeDefinition,
        unit: &mut BattleUnit,
        slot: &mut UnitSlot,
    ) -> Option<BattleSound> {
        let squad = slot.squad_mut().filter(|_| unit.is_played())?;
        let step = unit.input().reserve_step.filter(|_| squad.order().has_reserve());
        if let Some(step) = step {
            squad.choose(step);
        }
        unit.know_reserve(squad.order().has_reserve());
        let sound = exchange.choice_sound.clone().filter(|_| step.is_some());
        sound.map(BattleSound::everywhere)
    }

    /// Notes the units that have left for another borg of their squads.
    pub(super) fn count_exchanges(&mut self) {
        let Some(exchange) = &self.rules.definition.exchange else {
            return;
        };
        for (unit, slot) in self.units.iter().zip(&mut self.slots) {
            let state = unit.state();
            if state.is_gone && state.departure.is_some() && slot.return_ticks.is_none() {
                slot.return_ticks = Some(exchange.return_ticks);
                slot.replaced = Some(ReplacedUnit {
                    place: StartPlace {
                        position: state.position,
                        facing: state.facing,
                    },
                    health: state.health,
                    height: unit.body().height,
                });
            }
        }
    }

    /// Lets the next borgs come once the wait after the previous ones is over.
    pub(super) fn bring_back(&mut self) -> Result<(), BattleError> {
        for index in 0..self.units.len() {
            let slot = &mut self.slots[index];
            let Some(ticks) = slot.return_ticks.filter(|_| self.units[index].state().is_gone) else {
                continue;
            };
            slot.return_ticks = ticks.checked_sub(1);
            if slot.return_ticks.is_some() || self.outcome.is_some() {
                continue;
            }
            let replaced = slot.replaced.take();
            if let Some(NextBorg { spawn, health }) = slot.next_borg(replaced.as_ref()) {
                let place = match replaced {
                    Some(replaced) => {
                        self.events.push(BattleEvent::Relieved { unit: UnitId(index) });
                        replaced.place
                    }
                    None => self.arrival().next(&spawn, index),
                };
                let spawn = UnitSpawn {
                    is_first: false,
                    ..self.arriving(spawn, place, NEXT_ARRIVAL)
                };
                // A replacement takes over its slot's immutable rules, never
                // the previous member's memory, AI state or random stream.
                let previous = &self.units[index];
                let prepared = if let Some(borg) = previous.prepared_form(&spawn.profile) {
                    (borg, previous.scope_rules())
                } else if let Some(maps) = self.profiles.reserves.get(&UnitId(index)) {
                    let borg = maps
                        .iter()
                        .find(|(p, _)| std::sync::Arc::ptr_eq(p, &spawn.profile))
                        .map_or_else(|| spawn.profile.own_script_value(), |(_, data)| data.clone());
                    (borg, previous.scope_rules())
                } else {
                    // Even when there was no budget for reserve maps, this
                    // slot already owns a private copy of the battle rules.
                    self.profiles
                        .take_values(&spawn.profile, Some(previous))
                        .unwrap_or_else(|| (spawn.profile.own_script_value(), previous.scope_rules()))
                };
                let mut unit = BattleUnit::new(&self.rules, spawn, self.chance.u64(..), Some(prepared))?;
                unit.inherit_forms(&mut self.units[index]);
                // Last resorts and newly registered profiles need not
                // have been in the original bench.
                unit.prepare_forms(&self.fighter_forms(unit.profile()));
                if let Some(health) = health {
                    unit.start_with(health);
                }
                if let Some(replaced) = replaced {
                    unit.start_as_tall_as(replaced.height);
                }
                self.units[index] = unit;
                self.events.push(BattleEvent::Arrived { unit: UnitId(index) });
            }
        }
        Ok(())
    }
}
