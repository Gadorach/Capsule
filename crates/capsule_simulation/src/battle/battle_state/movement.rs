use std::sync::Arc;

use glam::Vec3;

use super::Battle;
use crate::battle::crowd::Crowd;
use crate::battle::footings::Footings;
use crate::battle::passengers::follow_shots;
use crate::battle::projectile::{Launch, Pull, Surroundings};
use crate::battle::stage_limits::StageKeeper;
use crate::battle::{BattleError, BattleEvent, Ground, Projectile};
use crate::input::UnitCommand;
use crate::unit::{Aimable, ShotOrder, Struck, UnitId};

/// What a unit shoots or why it could not act, or nothing when it has left or stands still.
type ActedUnit = Option<Result<Vec<ShotOrder>, BattleError>>;

/// What the things that have been shot can see as they move.
struct ShotScene {
    pulls: Vec<Pull>,
    /// The units, when something looks at them.
    around: Option<Arc<Surroundings>>,
}

/// How the units and what they shoot move.
impl Battle {
    /// Makes the units act.
    ///
    /// A unit changes nothing but itself here, so that they can all act at the same time.
    pub(super) fn move_units<Mark>(
        &mut self,
        commands: Vec<Option<UnitCommand>>,
        mark: impl Fn() -> Mark + Sync,
        moved: impl Fn(Mark, UnitId, &super::BattleUnit) + Sync,
    ) -> Vec<ActedUnit> {
        let (rules, arena, profiles) = (&self.rules, &self.arena, &self.profiles);
        let least_bulk = rules.definition.least_carrying_bulk;
        let carriers = self.units.iter().enumerate();
        let carriers: Vec<_> = carriers
            .filter_map(|(index, unit)| unit.carrier(UnitId(index), least_bulk))
            .chain(self.projectiles.iter().filter_map(Projectile::carrier))
            .collect();
        let units = self.units.iter_mut().zip(commands).enumerate().collect();
        self.threads.map(units, |(index, (unit, command))| {
            let ground = Ground {
                arena,
                carriers: &carriers,
                unit: UnitId(index),
            };
            let acts = !unit.state().is_gone && !unit.is_still;
            acts.then(|| {
                let start = mark();
                let result = unit.advance(rules, &ground, profiles, command);
                moved(start, ground.unit, unit);
                result
            })
        })
    }

    /// Does what the units have asked for while they acted, and gives what they shoot.
    ///
    /// One unit comes after another, since the number of a projectile decides its luck.
    pub(super) fn follow_units(&mut self, orders: Vec<ActedUnit>) -> Result<Vec<Projectile>, BattleError> {
        let mut shots = Vec::new();
        let mut time_stops = Vec::new();
        let exchange = self.rules.definition.exchange.as_ref();
        let units = self.units.iter_mut().zip(&mut self.slots).zip(orders);
        for (index, ((unit, slot), orders)) in units.enumerate() {
            let Some(orders) = orders else { continue };
            let orders = orders?;
            let id = UnitId(index);
            if let Some(exchange) = exchange {
                self.sounds.extend(Self::follow_choice(exchange, unit, slot));
            }
            for order in orders {
                self.shot_count += 1;
                let launch = Launch::by_unit(id, unit, order, self.shot_count);
                if self.projectiles.iter_mut().any(|shot| shot.renew(&launch)) {
                    continue;
                }
                if let Some(shot) = Projectile::new(launch, &self.rules.behaviours) {
                    shots.push(shot);
                }
            }
            time_stops.extend(unit.take_time_stop().map(|ticks| (id, ticks)));
            // Those the hits of this tick ask for are seen from the next one, like what else the hits do.
            let glows = unit.take_glows().into_iter();
            self.events
                .extend(glows.map(|request| BattleEvent::Glowed { unit: id, request }));
            let missed = unit.take_missed_ammunition().into_iter();
            self.events
                .extend(missed.map(|ammunition| BattleEvent::OutOfAmmunition {
                    unit: id,
                    ammunition: ammunition.into(),
                }));
        }
        for (unit, ticks) in time_stops {
            self.ask_time_stop(unit, ticks);
        }
        self.start_shots(shots)
    }

    /// Lets what has just appeared start, seeing the units around it when it does.
    pub(super) fn start_shots(&mut self, shots: Vec<Projectile>) -> Result<Vec<Projectile>, BattleError> {
        let sees_units = shots.iter().any(Projectile::sees_units);
        let around =
            sees_units.then(|| Arc::new(Surroundings::new(&self.units, &self.projectiles, &self.arena)));
        let mut started = Vec::with_capacity(shots.len());
        for mut shot in shots {
            if let Some(around) = around.as_ref().filter(|_| shot.sees_units()) {
                shot.look_around(Arc::clone(around));
            }
            let owner = &mut self.units[shot.owner.0];
            shot = owner.performance(&self.rules, &self.arena).start(shot)?;
            if shot
                .definition()
                .is_some_and(|definition| definition.moves_at_once)
            {
                shot = self.move_at_once(shot)?;
            }
            started.push(shot);
        }
        Ok(started)
    }

    /// Lets something that has just left go a tick of its way, at the end of which it starts to strike.
    fn move_at_once(&mut self, shot: Projectile) -> Result<Projectile, BattleError> {
        let scene = self.shot_scene(shot.sees_units());
        let target = self.followed(&shot);
        let mut shot = self.move_shot(shot, target, &scene)?;
        for shove in shot.look_away() {
            self.units[shove.unit.0].take_shove(&shove);
        }
        shot.restart_swing();
        Ok(shot)
    }

    fn shot_scene(&self, sees_units: bool) -> ShotScene {
        ShotScene {
            pulls: Pull::all(&self.projectiles),
            around: sees_units
                .then(|| Arc::new(Surroundings::new(&self.units, &self.projectiles, &self.arena))),
        }
    }

    /// What something that has been shot follows, as long as it is still there.
    fn followed(&self, shot: &Projectile) -> Option<Aimable> {
        let target = self.aimable(shot.target?);
        target.filter(|target| match target.what {
            Struck::Unit(unit) => self.units[unit.0].is_fighting(),
            Struck::Thing(_) | Struck::Obstacle(_) | Struck::Decor(_) => true,
        })
    }

    /// Moves something that has been shot for one tick.
    fn move_shot(
        &mut self,
        mut shot: Projectile,
        target: Option<Aimable>,
        scene: &ShotScene,
    ) -> Result<Projectile, BattleError> {
        let owner = &mut self.units[shot.owner.0];
        shot.start_tick(owner, target);
        shot.notice(&scene.pulls);
        if let Some(around) = scene.around.as_ref().filter(|_| shot.sees_units()) {
            shot.look_around(Arc::clone(around));
        }
        let arena = &self.arena;
        let performance = owner.performance(&self.rules, arena);
        let movement = |shot: &mut Projectile| shot.advance(arena, target, &scene.pulls);
        let mut shot = performance.advance(shot, movement, &scene.pulls, scene.around.is_some())?;
        shot.follow_trails();
        Ok(shot)
    }

    /// Fades what is still seen of the projectiles that are over.
    fn fade_afterglows(&mut self) {
        let units = &self.units;
        self.afterglows.retain_mut(|glow| {
            if units[glow.owner.0].is_still {
                glow.settle();
                return true;
            }
            glow.fade()
        });
    }

    /// Moves what has been shot, and gives the pairs of units that some of it pulls to one another.
    pub(super) fn move_projectiles(&mut self) -> Result<Vec<[UnitId; 2]>, BattleError> {
        self.fade_afterglows();
        let mut shoves = Vec::new();
        let mut pulled = Vec::new();
        let sees_units = self.projectiles.iter().enumerate().any(|(i, shot)| {
            if !shot.sees_units() {
                return false;
            }
            if !self.rules.engine.native_updates {
                return true;
            }
            let owner = &self.units[shot.owner.0];
            if shot.waits_for_ally() {
                // The sole transition reads the owner from this snapshot.
                // When closed, neither pass inspects the other fighters.
                return owner.is_fighting() && owner.state().known_target().is_some_and(|t| t.is_ally);
            }
            !shot.waits_for_call()
                || !owner.state().calls.is_empty()
                || self.projectiles[..i]
                    .iter()
                    .any(|earlier| earlier.owner == shot.owner)
        });
        let scene = self.shot_scene(sees_units);
        let targets = self
            .projectiles
            .iter()
            .map(|projectile| self.followed(projectile));
        let targets: smallvec::SmallVec<[_; 8]> = targets.collect();
        // Resolve all targets before moving the first projectile. Map the
        // owned vector in order so the collector can reuse its allocation.
        let mut targets = targets.into_iter();
        let moved = std::mem::take(&mut self.projectiles)
            .into_iter()
            .map(|mut projectile| {
                let target = targets.next().expect("one target per projectile");
                if let Some(host) = projectile.host() {
                    projectile.follow_host(self.units[host.0].as_host(host, projectile.team()));
                }
                if self.units[projectile.owner.0].is_still {
                    projectile.settle();
                    return Ok(projectile);
                }
                let mut projectile = self.move_shot(projectile, target, &scene)?;
                let given = projectile.look_away();
                pulled.extend(projectile.pulled_pair(&given));
                shoves.extend(given);
                Ok(projectile)
            });
        self.projectiles = moved.collect::<Result<_, BattleError>>()?;
        for shove in shoves {
            self.units[shove.unit.0].take_shove(&shove);
        }
        for unit in &mut self.units {
            unit.forget_calls();
        }
        Ok(pulled)
    }

    /// Keeps what has been shot from going through what is solid, and takes along what stands on it.
    ///
    /// What can stand on something is set down on it first, then once more if something pushes it.
    pub(super) fn separate_shots(&mut self) {
        // Ordinary bullets have swept hits but nothing to stand on or
        // push apart. Still release passengers when their platform vanished.
        if !self.projectiles.iter().any(Projectile::needs_separation) {
            for shot in &mut self.projectiles {
                shot.wall_push = Vec3::ZERO;
            }
            follow_shots(&mut self.units, &self.projectiles);
            return;
        }
        self.set_shots_down(None);
        let placed: Vec<_> = self.projectiles.iter().map(|shot| shot.position).collect();
        let crowd = Crowd {
            arena: &self.arena,
            immovable_weight: self.rules.definition.immovable_weight,
        };
        crowd.separate_shots(&mut self.units, &mut self.projectiles);
        crowd.clear_shots(&mut self.projectiles);
        self.set_shots_down(Some(&placed));
        StageKeeper::new(&self.arena, &self.rules.definition).keep_shots(&mut self.projectiles);
        follow_shots(&mut self.units, &self.projectiles);
    }

    /// Sets down what has been shot on what can carry it: all of it, or only what has left some places.
    fn set_shots_down(&mut self, placed: Option<&[Vec3]>) {
        let footings = Footings {
            arena: &self.arena,
            units: &self.units,
            least_bulk: self.rules.definition.least_carrying_bulk,
        };
        footings.set_down(&mut self.projectiles, placed);
    }

    /// Keeps the units inside the stage, those that are a part of another one going with it.
    ///
    /// Something pulls the units of each pair of `pulled` to one another.
    pub(super) fn keep_units(&mut self, pulled: &[[UnitId; 2]]) {
        StageKeeper::new(&self.arena, &self.rules.definition).keep_units(&mut self.units, pulled);
        self.seat_riders();
    }

    /// Ends the oldest of the things like a shot when its unit already has as many as it can.
    pub(super) fn make_room(&mut self, shot: &Projectile) {
        let Some(most) = shot.definition().and_then(|definition| definition.at_most) else {
            return;
        };
        let is_like = |other: &&mut Projectile| {
            other.owner == shot.owner && other.name == shot.name && !other.is_gone()
        };
        let mut others: Vec<_> = self.projectiles.iter_mut().filter(is_like).collect();
        if others.len() >= most
            && let Some(oldest) = others.first_mut()
        {
            oldest.vanish();
        }
    }
}
