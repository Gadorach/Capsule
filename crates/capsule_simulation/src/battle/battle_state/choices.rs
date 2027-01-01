use std::sync::Arc;

use super::Battle;
use crate::battle::foes::Foes;
use crate::battle::mind::{PlayedUnit, Scene};
use crate::battle::target_choice::TargetChoice;
use crate::battle::{BattleError, BattleUnit, Projectile};
use crate::input::UnitCommand;
use crate::unit::{Aimable, Struck, UnitId};

/// What the units aim at, and what they are asked to do.
impl Battle {
    pub(super) fn aim(&mut self) {
        let foes = Foes::new(&self.units, &self.projectiles);
        let carrier = |unit| self.leader(unit);
        let locks = self.units.iter().enumerate().map(|(index, unit)| {
            let choice = TargetChoice::new(unit, &self.units, &self.projectiles);
            let is_held =
                |shot: &&Projectile| shot.locks_aim && shot.owner == UnitId(index) && !shot.is_gone();
            let lock = match self.projectiles.iter().find(is_held) {
                Some(shot) => unit.lock().held(shot.held_unit().map(Struck::Unit)),
                None => unit.lock().follow(&choice, carrier),
            };
            (lock, lock.target(&choice))
        });
        let locks: Vec<_> = locks.collect();
        for (unit, (lock, target)) in self.units.iter_mut().zip(locks) {
            let foes = foes.of_team(unit.state().team);
            unit.aim(lock, target, foes);
        }
    }

    /// Something a unit or a projectile follows, unless nothing is left of it.
    pub(super) fn aimable(&self, what: Struck) -> Option<Aimable> {
        match what {
            Struck::Unit(unit) => Some(self.units.get(unit.0)?.aimable(unit)),
            Struck::Thing(number) => {
                let mut projectiles = self.projectiles.iter();
                projectiles
                    .find(|projectile| projectile.number == number)?
                    .aimable()
            }
            Struck::Obstacle(_) | Struck::Decor(_) => None,
        }
    }

    fn take_scene(&mut self) -> Arc<Scene> {
        Arc::new(Scene {
            arena: Arc::clone(&self.arena),
            units: std::mem::take(&mut self.units),
            marks: self.slots.iter().map(|slot| slot.is_marked).collect(),
            projectiles: std::mem::take(&mut self.projectiles),
            hits: std::mem::take(&mut self.hits),
        })
    }

    fn restore_scene(&mut self, scene: Arc<Scene>, minds: Vec<Option<crate::battle::mind::MindState>>) {
        // A script that keeps the scene keeps a copy of it.
        let scene = Arc::unwrap_or_clone(scene);
        self.units = scene.units;
        self.projectiles = scene.projectiles;
        self.hits = scene.hits;
        for (unit, mind) in self.units.iter_mut().zip(minds) {
            unit.give_mind(mind);
        }
    }

    /// Prepare stock fighters' private starting values before the first
    /// tick. Target selection and commands still use the live battle.
    pub fn prepare_opening_minds(&mut self) -> usize {
        if !self.rules.engine.native_updates {
            return 0;
        }
        let mut minds: Vec<_> = self.units.iter_mut().map(BattleUnit::take_mind).collect();
        let scene = self.take_scene();
        let mut ready = 0;
        for (index, mind) in minds.iter_mut().enumerate() {
            if let Some(mind) = mind {
                let me = PlayedUnit::new(UnitId(index), &scene.units[index]);
                ready += usize::from(mind.prepare_opening(&self.rules.mind_engine, &scene, me));
            }
        }
        self.restore_scene(scene, minds);
        ready
    }

    /// What the minds ask their units to do, or nothing for the units without a mind.
    pub(super) fn think(
        &mut self,
        decision: impl Fn(bool) + Sync,
    ) -> Result<Vec<Option<UnitCommand>>, BattleError> {
        let mut minds: Vec<_> = self.units.iter_mut().map(BattleUnit::take_mind).collect();
        let scene = self.take_scene();
        let (engine, everyone_plays) = (&self.rules.mind_engine, self.lets_play());
        // Keep results in unit order but don't schedule the player, arrivals
        // or defeated units. An idle AI still supplies its neutral command.
        let mut decisions: Vec<_> = minds
            .iter()
            .map(|mind| mind.as_ref().map(|_| Ok(UnitCommand::default())))
            .collect();
        let mut thinkers: smallvec::SmallVec<[_; 8]> = minds
            .iter_mut()
            .zip(&mut decisions)
            .enumerate()
            .filter_map(|(index, (mind, slot))| {
                let mind = mind.as_mut()?;
                (everyone_plays && scene.units[index].is_ready()).then_some((index, mind, slot))
            })
            .collect();
        self.threads.decide(&mut thinkers, |(index, mind, slot)| {
            decision(true);
            let me = PlayedUnit::new(UnitId(*index), &scene.units[*index]);
            **slot = Some(mind.think(engine, &scene, me));
            decision(false);
        });
        drop(thinkers);
        self.restore_scene(scene, minds);
        // The first failure is always the one of the same unit, whichever thread has met one first.
        let decisions: Result<_, _> = decisions.into_iter().map(Option::transpose).collect();
        Ok(decisions?)
    }

    /// What each unit is asked to do, or nothing for the units nobody plays for now.
    pub(super) fn commands(
        &self,
        decisions: &[Option<UnitCommand>],
        command: impl Fn(UnitId) -> UnitCommand,
    ) -> Vec<Option<UnitCommand>> {
        let units = self.units.iter().zip(decisions).enumerate();
        let commands = units.map(|(index, (unit, decision))| {
            let is_played = self.lets_play() && !unit.state().is_gone && !unit.is_still;
            is_played.then(|| decision.unwrap_or_else(|| command(UnitId(index))))
        });
        commands.collect()
    }
}
