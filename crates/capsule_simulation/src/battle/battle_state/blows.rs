use std::collections::BTreeMap;

use super::Battle;
use crate::battle::strike::{FoundHit, HitSearch, StrikeSource};
use crate::battle::{BattleError, BattleEvent, BattleSound, Projectile};
use crate::unit::{HitReport, Struck, UnitId, UnitSound};

/// Ticks before what a projectile leaves where it has struck something appears.
const TICKS_AFTER_STRIKE: u32 = 1;

/// What hits what, and what comes of it.
impl Battle {
    pub(super) fn strike<Mark>(
        &mut self,
        mark: impl Fn(&Projectile, &super::BattleUnit) -> Mark,
        mut contact: impl FnMut(Mark, &Projectile, &super::BattleUnit, &HitReport),
    ) -> Result<(), BattleError> {
        for unit in self.units.iter_mut().filter(|unit| !unit.is_still) {
            unit.go_on_striking();
        }
        for projectile in &mut self.projectiles {
            if !self.units[projectile.owner.0].is_still {
                projectile.go_on_striking();
            }
        }
        for unit in &mut self.units {
            unit.rank_swings(&mut self.swing_count);
        }
        for projectile in &mut self.projectiles {
            projectile.swing.take_rank(&mut self.swing_count);
        }
        let search = HitSearch::new(
            &self.rules,
            &self.teams,
            (&self.units, &self.projectiles, self.obstacles.all()),
            self.arena.decor(),
        );
        let found = search.find(self.threads);
        self.hits.clear();
        let mut gains: BTreeMap<usize, f32> = BTreeMap::new();
        for mut hit in found {
            let observed = match (hit.source, hit.struck) {
                (StrikeSource::Projectile(index), Struck::Unit(victim))
                    if !hit.report.strike.only_touches =>
                {
                    Some((
                        mark(&self.projectiles[index], &self.units[victim.0]),
                        index,
                        victim,
                    ))
                }
                _ => None,
            };
            self.note_strike(&hit);
            let mut report = hit.report.clone();
            match hit.struck {
                Struck::Obstacle(index) => {
                    self.wear_obstacle(index, &report)?;
                    self.strike_scenery(report)?;
                }
                Struck::Decor(_) => self.strike_scenery(report)?,
                Struck::Thing(number) => {
                    if report.is_guarded
                        && let Some(owner) = hit.covered
                    {
                        self.units[owner.0].guard(&self.rules, report.clone())?;
                        self.units[report.attacker.0].give(&self.rules, report.clone())?;
                    }
                    self.strike_thing(number, report)?;
                }
                Struck::Unit(victim) if report.is_shielded => {
                    self.units[victim.0].guard(&self.rules, report.clone())?;
                    self.units[report.attacker.0].give(&self.rules, report)?;
                }
                Struck::Unit(victim) if report.is_guarded => {
                    let team = self.units[report.attacker.0].state().team;
                    *gains.entry(team).or_default() +=
                        self.units[victim.0].parry(&self.rules, report.clone())?;
                    self.units[report.attacker.0].give(&self.rules, report)?;
                }
                Struck::Unit(victim) => {
                    let health = self.units[victim.0].state().health;
                    let gathered = self.units[victim.0].receive(&self.rules, report.clone())?;
                    if report.strike.only_touches {
                        continue;
                    }
                    report.is_withstood = self.units[victim.0].state().withstands;
                    hit.report.is_withstood = report.is_withstood;
                    let team = self.units[report.attacker.0].state().team;
                    *gains.entry(team).or_default() += gathered;
                    let state = self.units[victim.0].state();
                    let left = state.health;
                    if !report.strike.heals {
                        report.dealt = state.damage;
                    }
                    self.count_hit(hit.source, &report, (victim, health - left));
                    self.units[report.attacker.0].give(&self.rules, report.clone())?;
                    self.hits.push(report);
                }
            }
            hit.report.contact = hit.impact;
            if let Some((start, index, victim)) = observed {
                contact(
                    start,
                    &self.projectiles[index],
                    &self.units[victim.0],
                    &hit.report,
                );
            }
            self.hear_hit(&hit);
            self.show_hit(&hit)?;
        }
        self.gather(&gains);
        self.gather_remains(TICKS_AFTER_STRIKE);
        self.give_back();
        self.hear_projectiles();
        self.show_projectiles()?;
        let left = self.projectiles.iter().flat_map(Projectile::afterglows);
        self.afterglows.extend(left);
        self.projectiles.retain(|projectile| !projectile.is_gone());
        for unit in &mut self.units {
            unit.regain();
        }
        self.list_launched();
        for unit in self.units.iter_mut().filter(|unit| !unit.is_still) {
            unit.advance_swings();
        }
        for projectile in &mut self.projectiles {
            projectile.swing.forget();
        }
        Ok(())
    }

    /// Lets what strikes know what it has struck.
    fn note_strike(&mut self, hit: &FoundHit) {
        let strike = &hit.report.strike;
        if let Some(swing) = self.swing_mut(hit.source) {
            match hit.struck {
                Struck::Unit(unit) if hit.report.is_guarded => swing.cover(unit),
                struck => swing.touch(struck, strike.repeat_ticks),
            }
            if let Some(unit) = hit.covered {
                swing.cover(unit);
            }
        }
        let index = match hit.source {
            StrikeSource::Swing { unit, .. } => {
                self.units[unit].push(hit.recoil);
                return;
            }
            StrikeSource::Projectile(index) => index,
        };
        let projectile = &mut self.projectiles[index];
        if !hit.alters.is_empty() {
            projectile.change(&hit.alters, &self.rules.definition.shot_changes);
            return;
        }
        let host = match hit.struck {
            Struck::Unit(unit) => Some(self.units[unit.0].as_host(unit, projectile.team())),
            Struck::Thing(_) | Struck::Obstacle(_) | Struck::Decor(_) => None,
        };
        projectile.note_strike(hit.report.contact, hit.report.is_guarded, host);
        if let Struck::Unit(unit) = hit.struck
            && !hit.report.is_guarded
        {
            projectile.note_unit(unit, hit.spot.joint());
        }
        if matches!(hit.struck, Struck::Obstacle(_) | Struck::Decor(_)) {
            projectile.note_obstacle();
        }
        let is_for_unit = projectile.definition().is_some_and(|shot| shot.strikes_for_unit);
        if is_for_unit && matches!(hit.struck, Struck::Unit(_)) {
            self.units[projectile.owner.0].touch_afar();
        }
        if !strike.pierces {
            projectile.recoil(hit.recoil);
            projectile.stop(hit.report.contact);
        }
    }

    /// Takes hit points from something that has been shot, which stands what its unit does.
    fn strike_thing(&mut self, number: u64, report: HitReport) -> Result<(), BattleError> {
        let mut projectiles = self.projectiles.iter_mut();
        let Some(projectile) = projectiles.find(|projectile| projectile.number == number) else {
            return Ok(());
        };
        let damage = if report.strike.heals || projectile.health().is_none() {
            0.0
        } else {
            self.units[projectile.owner.0].withstand(&self.rules, report)?
        };
        projectile.withstand(damage);
        Ok(())
    }

    /// Takes hit points from something that stands on the stage, which feels nothing but damage.
    fn wear_obstacle(&mut self, index: usize, report: &HitReport) -> Result<(), BattleError> {
        if !report.strike.heals && report.strike.damage > 0.0 {
            let damage = self.units[report.attacker.0].break_down(&self.rules, report.clone())?;
            if self.obstacles.withstand(index, damage, &mut self.arena) {
                self.events.push(BattleEvent::ObstacleBroken { obstacle: index });
                let debris = &self.rules.definition.obstacles.debris;
                self.obstacles.scatter(index, debris, &mut self.chance);
                self.hear_break(index);
                self.show_break(index, report.attacker)?;
            }
        }
        Ok(())
    }

    /// Tells a unit that it has struck something of the stage, which belongs to nobody.
    fn strike_scenery(&mut self, report: HitReport) -> Result<(), BattleError> {
        self.units[report.attacker.0].give(&self.rules, report.clone())?;
        self.hits.push(report);
        Ok(())
    }

    /// Tells each unit what it has shot that is still there.
    fn list_launched(&mut self) {
        for (index, unit) in self.units.iter_mut().enumerate() {
            let shots = self.projectiles.iter();
            let theirs = shots.filter(|shot| shot.owner == UnitId(index));
            unit.list_launched(theirs.map(|shot| shot.name.clone()).collect());
        }
    }

    /// Gives the units what the projectiles that are over took from them.
    fn give_back(&mut self) {
        let is_back = |projectile: &&Projectile| projectile.is_gone() && !projectile.is_lost;
        for projectile in self.projectiles.iter().filter(is_back) {
            if let Some(shot) = projectile.definition() {
                self.units[projectile.owner.0].take_back(shot, &self.rules, &self.arena);
            }
        }
    }

    /// Tells who explodes, and the unit that has caused it.
    pub(super) fn explode(&mut self) -> Result<(), BattleError> {
        for index in 0..self.units.len() {
            if !self.units[index].take_explosion() {
                continue;
            }
            let state = self.units[index].state();
            let by = state.hit.as_ref().map(|hit| hit.attacker);
            let position = state.position;
            self.events.push(BattleEvent::Exploded {
                unit: UnitId(index),
                by,
            });
            self.show_explosion(UnitId(index))?;
            if let Some(explosion) = &self.rules.definition.sounds.explosion {
                let sound = UnitSound::Played {
                    sound: explosion.sound.clone(),
                    is_near: false,
                };
                let sound = BattleSound {
                    unit: Some(UnitId(index)),
                    position: Some(position),
                    sound,
                };
                self.late_sounds.add(explosion.delay, sound);
            }
            let killer = by.and_then(|by| self.units.get_mut(by.0));
            if let Some(killer) = killer.filter(|killer| killer.is_fighting()) {
                killer.rejoice(&self.rules)?;
            }
        }
        Ok(())
    }
}
