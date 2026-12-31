use std::collections::BTreeMap;

use glam::Vec3;

use super::Battle;
use crate::arena::Arena;
use crate::battle::force::{Squad, UnitSlot};
use crate::battle::{
    Afterglow, BattleClock, BattleEvent, BattleOutcome, BattleRules, BattleSound, BattleUnit, Debris,
    LastBlow, Obstacle, Projectile, StateDigest, TeamState, UnitSpawn,
};
use crate::unit::{HitReport, Struck, UnitId};

/// What can be seen of a battle.
impl Battle {
    /// A number that sums up everything a tick can change.
    ///
    /// Two battles with the same rules, the same borgs and the same number go on in the same way with the same inputs.
    #[must_use]
    pub fn digest(&self) -> u64 {
        StateDigest::of(self)
    }

    /// The units, with their identifiers.
    pub fn units(&self) -> impl Iterator<Item = (UnitId, &BattleUnit)> {
        self.units
            .iter()
            .enumerate()
            .map(|(index, unit)| (UnitId(index), unit))
    }

    /// A unit.
    #[must_use]
    pub fn unit(&self, id: UnitId) -> Option<&BattleUnit> {
        self.units.get(id.0)
    }

    /// What the units have shot.
    #[must_use]
    pub fn projectiles(&self) -> &[Projectile] {
        &self.projectiles
    }

    /// What a unit aims at, when it is something that has been shot.
    #[must_use]
    pub fn thing_aimed_at(&self, id: UnitId) -> Option<&Projectile> {
        let Struck::Thing(number) = self.unit(id)?.state().target?.what else {
            return None;
        };
        let mut things = self.projectiles.iter();
        things.find(|thing| thing.number == number)
    }

    /// Place of what a unit aims at, where that is now.
    #[must_use]
    pub fn place_aimed_at(&self, id: UnitId) -> Option<Vec3> {
        let target = self.unit(id)?.state().target?;
        match target.as_unit() {
            Some(unit) => self.unit(unit).map(BattleUnit::target_point),
            None => Some(self.thing_aimed_at(id)?.aimable()?.centre),
        }
    }

    /// What is still seen of the projectiles that are over.
    #[must_use]
    pub fn afterglows(&self) -> &[Afterglow] {
        &self.afterglows
    }

    /// What stands on the stage and can be broken.
    #[must_use]
    pub fn obstacles(&self) -> &[Obstacle] {
        self.obstacles.all()
    }

    /// What flies away from the obstacles that have broken.
    #[must_use]
    pub fn debris(&self) -> &[Debris] {
        self.obstacles.debris()
    }

    /// The hits of the last tick.
    #[must_use]
    pub fn hits(&self) -> &[HitReport] {
        &self.hits
    }

    /// The teams, by number.
    #[must_use]
    pub const fn teams(&self) -> &BTreeMap<usize, TeamState> {
        &self.teams
    }

    /// What has happened in the last tick, besides the hits.
    #[must_use]
    pub fn events(&self) -> &[BattleEvent] {
        &self.events
    }

    /// What is heard in the last tick.
    #[must_use]
    pub fn sounds(&self) -> &[BattleSound] {
        &self.sounds
    }

    /// The time left, when the battle has an end.
    #[must_use]
    pub const fn clock(&self) -> Option<BattleClock> {
        self.clock
    }

    /// Whether losing a unit counts among the marked units of its team.
    #[must_use]
    pub fn is_marked(&self, id: UnitId) -> bool {
        self.slots.get(id.0).is_some_and(|slot| slot.is_marked)
    }

    /// Whether the voice of a unit is not heard for now.
    #[must_use]
    pub fn is_silent(&self, id: UnitId) -> bool {
        self.slots.get(id.0).is_some_and(|slot| slot.is_silent)
    }

    /// Whether a unit is still appearing.
    #[must_use]
    pub fn expects_units(&self) -> bool {
        let mut units = self.units.iter().map(BattleUnit::state);
        units.any(|unit| unit.arrival.is_some() && !unit.is_gone)
    }

    /// How the battle has ended, once it has.
    #[must_use]
    pub const fn outcome(&self) -> Option<BattleOutcome> {
        self.outcome
    }

    /// What has beaten the first team that lost, unless the time was over.
    #[must_use]
    pub const fn last_blow(&self) -> Option<LastBlow> {
        self.last_blow
    }

    /// The borgs that can come after a unit in its squad, in order.
    pub fn waiting(&self, id: UnitId) -> impl Iterator<Item = &UnitSpawn> {
        self.squad_of(id).into_iter().flat_map(Squad::waiting)
    }

    /// Position among those of the one that comes next, when its player can call it.
    #[must_use]
    pub fn chosen(&self, id: UnitId) -> Option<usize> {
        self.squad_of(id)
            .filter(|_| self.rules.definition.exchange.is_some())
            .and_then(|squad| squad.order().chosen())
    }

    /// Positions in the squad of a unit of the borgs that have fought.
    pub fn fought(&self, id: UnitId) -> impl Iterator<Item = usize> {
        let squads = self.squad_of(id).into_iter();
        squads.flat_map(|squad| squad.order().fought())
    }

    /// Hit points that the borgs of the squad of a unit have left, in order, those that have lost none having nothing.
    pub fn squad_health(&self, id: UnitId) -> Vec<Option<f32>> {
        let Some((squad, unit)) = self.squad_of(id).zip(self.units.get(id.0)) else {
            return Vec::new();
        };
        let state = unit.state();
        let left = if state.is_defeated {
            0.0
        } else {
            state.health / state.maximum_health
        };
        let current = squad.order().current();
        let members = squad.members().enumerate();
        members
            .map(|(position, (spawn, health))| {
                let is_there = position == current && health != Some(0.0);
                let own = || self.rules.further_levels.health(spawn);
                if is_there {
                    own().map(|own| own * left)
                } else {
                    health
                }
            })
            .collect()
    }

    fn squad_of(&self, id: UnitId) -> Option<&Squad> {
        self.slots.get(id.0)?.squad_of()
    }

    /// The unit another one is a part of, as long as the two are one.
    #[must_use]
    pub fn leader(&self, id: UnitId) -> Option<UnitId> {
        self.fusions.iter().find_map(|fusion| fusion.carrier(id))
    }

    /// Whether a unit has left and nothing more comes in its place.
    #[must_use]
    pub fn is_out(&self, id: UnitId) -> bool {
        let is_gone = self.unit(id).is_none_or(|unit| unit.state().is_gone);
        is_gone && !self.slots.get(id.0).is_some_and(UnitSlot::is_taken)
    }

    /// Whether the last borg of a unit has been defeated, even when the last resort goes on in its place.
    #[must_use]
    pub fn is_spent(&self, id: UnitId) -> bool {
        let awaits_last_resort = self.squad_of(id).is_some_and(Squad::awaits_last_resort);
        let goes_on = |unit: &BattleUnit| unit.spawn().is_free || unit.state().is_gone && awaits_last_resort;
        self.is_out(id) || self.unit(id).is_some_and(goes_on)
    }

    /// The arena.
    #[must_use]
    pub fn arena(&self) -> &Arena {
        &self.arena
    }

    /// The rules.
    #[must_use]
    pub fn rules(&self) -> &BattleRules {
        &self.rules
    }
}
