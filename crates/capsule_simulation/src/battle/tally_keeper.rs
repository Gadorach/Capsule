use super::strike::StrikeSource;
use super::{Battle, UnitTally};
use crate::unit::{ActiveSwing, HitReport, UnitId};

/// Counts what each unit has done, which decides nothing during the battle.
impl Battle {
    /// What a unit has done since the battle has begun.
    #[must_use]
    pub fn tally(&self, id: UnitId) -> Option<&UnitTally> {
        self.slots.get(id.0).map(|slot| &slot.tally)
    }

    /// Counts the attacks that start to strike.
    pub(super) fn count_attacks(&mut self) {
        let mut attacks = Vec::new();
        for (index, unit) in self.units.iter_mut().enumerate() {
            let target = unit.state().target.map(|target| target.unit);
            let starts = unit.swings_mut().filter_map(|swing| swing.take_start(target));
            attacks.extend(starts.map(|()| (UnitId(index), target)));
        }
        for projectile in &mut self.projectiles {
            let owner = &self.units[projectile.owner.0];
            let target = owner.state().target.map(|target| target.unit);
            let start = projectile.swing.take_start(target);
            attacks.extend(start.map(|()| (projectile.owner, target)));
        }
        for (attacker, target) in attacks {
            self.slots[attacker.0].tally.attacks += 1;
            if let Some(target) = target.filter(|target| self.are_enemies(attacker, *target)) {
                self.slots[target.0].tally.threats += 1;
            }
        }
    }

    /// Counts a hit, `damage` being the hit points its victim has lost.
    pub(super) fn count_hit(
        &mut self,
        source: StrikeSource,
        report: &HitReport,
        (victim, damage): (UnitId, f32),
    ) {
        if report.counts() {
            self.count_touch(source, report, victim);
        }
        if damage > 0.0 && self.outcome.is_none() {
            let giver = &mut self.slots[report.attacker.0].tally;
            if !report.is_ally {
                giver.damage_given += damage;
            } else if report.attacker != victim {
                giver.ally_damage += damage;
            }
            self.slots[victim.0].tally.damage_taken += damage;
        }
    }

    /// Counts a hit once for each unit that a swing reaches.
    fn count_touch(&mut self, source: StrikeSource, report: &HitReport, victim: UnitId) {
        let is_first = !report.is_ally && !std::mem::replace(&mut self.has_struck, true);
        let swing = self.swing_mut(source);
        let is_aimed = swing.as_ref().and_then(|swing| swing.aimed()) == Some(victim);
        let is_new = swing.is_some_and(|swing| swing.reach(victim));
        let giver = &mut self.slots[report.attacker.0].tally;
        giver.has_struck_first |= is_first;
        if !is_new {
            return;
        }
        if report.is_ally {
            giver.ally_hits += u32::from(report.attacker != victim);
        } else if !report.strike.is_incidental {
            giver.hits += 1;
        }
        let taker = &mut self.slots[victim.0].tally;
        if is_aimed && !report.is_ally && !report.strike.is_incidental {
            taker.struck += 1;
        } else {
            taker.struck_by_chance += 1;
        }
    }

    /// Counts the loss of a borg that was worth some energy.
    pub(super) fn count_loss(&mut self, victim: UnitId, by: Option<UnitId>, cost: f32) {
        let team = self.units[victim.0].state().team;
        for (index, (unit, slot)) in self.units.iter().zip(&mut self.slots).enumerate() {
            if index == victim.0 {
                slot.tally.losses += 1;
                slot.tally.energy_lost += cost;
            } else if unit.state().team == team {
                slot.tally.ally_losses += 1;
                slot.tally.ally_energy_lost += cost;
            }
        }
        if let Some(by) = by.filter(|by| self.are_enemies(*by, victim)) {
            let tally = &mut self.slots[by.0].tally;
            tally.defeats += 1;
            tally.energy_destroyed += cost;
        }
    }

    fn are_enemies(&self, first: UnitId, second: UnitId) -> bool {
        let team = |unit: UnitId| self.units[unit.0].state().team;
        team(first) != team(second)
    }

    /// The swing that something strikes with.
    pub(super) fn swing_mut(&mut self, source: StrikeSource) -> Option<&mut ActiveSwing> {
        match source {
            StrikeSource::Swing { unit, layer } => self.units[unit].swing_mut(layer),
            StrikeSource::Projectile(index) => Some(&mut self.projectiles[index].swing),
        }
    }
}
