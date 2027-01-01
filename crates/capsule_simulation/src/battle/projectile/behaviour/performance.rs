use std::sync::Arc;

use rhai::ImmutableString;

use super::compiled_phase::Stock;
use super::{CompiledBehaviour, CompiledPhase};
use crate::arena::Arena;
use crate::battle::Projectile;
use crate::battle::projectile::Pull;
use crate::script::{ScriptEngine, ScriptError, Stage, UnitScope};

/// Makes a projectile do what its behaviour says, with the values of its owner.
pub(in crate::battle) struct Performance<'a> {
    pub(in crate::battle) engine: &'a ScriptEngine,
    /// The values the expressions can read.
    pub(in crate::battle) scope: &'a mut UnitScope,
    /// The stage they can read.
    pub(in crate::battle) arena: &'a Arc<Arena>,
    /// Most phases that can follow each other in a tick.
    pub(in crate::battle) transition_limit: u32,
}

impl Performance<'_> {
    /// Starts the first phase of a projectile that has just appeared.
    pub(in crate::battle) fn start(self, projectile: Projectile) -> Result<Projectile, ScriptError> {
        if projectile.conduct.behaviour.is_none() {
            return Ok(projectile);
        }
        let mut projectile = self.perform(projectile, |stage, behaviour| {
            stage.enter(behaviour, behaviour.first.clone())
        })?;
        projectile.settle();
        Ok(projectile)
    }

    /// Goes on for one tick, `fly` moving the projectile and `pulls` being what pulls it when it is still.
    pub(in crate::battle) fn advance(
        self,
        mut projectile: Projectile,
        fly: impl FnOnce(&mut Projectile),
        pulls: &[Pull],
    ) -> Result<Projectile, ScriptError> {
        if projectile.conduct.behaviour.is_none() {
            fly(&mut projectile);
            projectile.send_runners();
            return Ok(projectile);
        }
        projectile.conduct.ticks += 1;
        let mut projectile = self.perform(projectile, |stage, behaviour| {
            stage.follow_transitions(behaviour)?;
            fly(stage.scope.projectile_mut());
            stage.follow_transitions(behaviour)?;
            if let Some(phase) = stage.phase(behaviour)
                && !(stage.engine.native_updates && stage.tick_stock(phase).is_some())
            {
                phase.tick.apply(stage.engine, stage.scope)?;
            }
            let projectile = stage.scope.projectile_mut();
            projectile.forget_strikes();
            projectile.follow_pulls_when_still(pulls);
            Ok(())
        })?;
        projectile.send_runners();
        Ok(projectile)
    }

    /// Runs something while the expressions can change the projectile.
    fn perform(
        mut self,
        mut projectile: Projectile,
        run: impl FnOnce(&mut Self, &CompiledBehaviour) -> Result<(), ScriptError>,
    ) -> Result<Projectile, ScriptError> {
        let Some(behaviour) = projectile.conduct.behaviour.clone() else {
            return Ok(projectile);
        };
        let own = std::mem::take(&mut projectile.conduct.own);
        let stage = Stage::new(Arc::clone(self.arena));
        self.scope.lend(projectile, own, stage);
        let result = run(&mut self, &behaviour);
        let (mut projectile, own) = self.scope.take_back();
        projectile.conduct.own = own;
        for ammunition in projectile.take_spent() {
            self.scope.unit_mut().spend(&ammunition);
        }
        for ammunition in projectile.take_regained() {
            self.scope.unit_mut().regain_shot(&ammunition);
        }
        projectile.choose_target(self.scope.unit().target);
        for opening in projectile.take_opened() {
            self.scope.unit_mut().open(&opening);
        }
        result.map(|()| projectile)
    }

    /// The phase of the projectile, unless it is gone.
    fn phase<'a>(&self, behaviour: &'a CompiledBehaviour) -> Option<&'a CompiledPhase> {
        let projectile = self.scope.projectile();
        let phase = behaviour.phase(&projectile.conduct.phase);
        phase.filter(|_| !projectile.is_gone())
    }

    fn follow_transitions(&mut self, behaviour: &CompiledBehaviour) -> Result<(), ScriptError> {
        for _ in 0..self.transition_limit {
            let Some(phase) = self.phase(behaviour) else {
                break;
            };
            let Some(next) = self.way_out(phase)? else {
                break;
            };
            phase.leave.apply(self.engine, self.scope)?;
            self.enter(behaviour, next)?;
        }
        Ok(())
    }

    fn way_out(&mut self, phase: &CompiledPhase) -> Result<Option<ImmutableString>, ScriptError> {
        if self.engine.native_updates && self.stays(phase) == Some(true) {
            return Ok(None);
        }
        for transition in &phase.transitions {
            if transition.when.is_true(self.engine, self.scope)? {
                return Ok(Some(transition.to.clone()));
            }
        }
        Ok(None)
    }

    // Reject only a closed transition. In particular, never skip either
    // of the two transition checks when a wire has actually been called.
    fn stays(&self, phase: &CompiledPhase) -> Option<bool> {
        let shot = self.scope.projectile();
        Some(match phase.stock? {
            Stock::Wire => !shot.is_called,
            Stock::ScatterFlight => {
                !(shot.has_struck
                    || shot.has_met_wall
                    || shot.is_outside
                    || shot.is_swallowed
                    || shot.is_over())
            }
            Stock::ScatterShrink => shot.size() >= 0.001,
            Stock::Shown => {
                let extra = shot.extra.as_map_ref().ok()?;
                rhai::INT::from(shot.conduct.ticks) <= extra.get("ticks")?.as_int().ok()?
            }
            Stock::Keeper => {
                let extra = shot.extra.as_map_ref().ok()?;
                let name = extra.get("keeper")?.as_immutable_string_ref().ok()?;
                self.scope.unit().launched.contains(&name)
            }
        })
    }

    // Entry still samples the piece's private RNG. Keep both transition
    // passes, including collisions on the very tick the piece starts fading.
    fn tick_stock(&mut self, phase: &CompiledPhase) -> Option<()> {
        match phase.stock? {
            Stock::Shown => shown(self.scope.projectile_mut()),
            Stock::ScatterFlight => {
                let share = self.scope.own_mut().get("share")?.as_float().ok()?;
                let shot = self.scope.projectile_mut();
                let speeding = shot.extra.as_map_ref().ok()?.get("speeding")?.as_float().ok()?;
                let next = shot.speed + speeding * share;
                if !next.is_finite() || crate::script::difference(next, 0.05).abs() <= f32::EPSILON {
                    return None;
                }
                shot.speed = next.max(0.05);
                Some(())
            }
            Stock::ScatterShrink => {
                let shot = self.scope.projectile_mut();
                shot.resize(shot.size() * 0.8);
                Some(())
            }
            Stock::Keeper | Stock::Wire => None,
        }
    }

    fn enter(&mut self, behaviour: &CompiledBehaviour, name: ImmutableString) -> Result<(), ScriptError> {
        let projectile = self.scope.projectile_mut();
        let Some(phase) = behaviour.phase(&name) else {
            // Only the end has no phase.
            projectile.vanish();
            return Ok(());
        };
        projectile.conduct.phase = name;
        projectile.conduct.ticks = 0;
        phase.enter.apply(self.engine, self.scope)
    }
}

// Read the two presentation tracks by reference. Leave malformed tracks
// to the original assignments, including their errors and write order.
fn shown(shot: &mut Projectile) -> Option<()> {
    let extra = shot.extra.as_map_ref().ok()?;
    let sample = |key: &str| {
        let keys = extra.get(key)?.as_array_ref().ok()?;
        crate::script::track(&keys, shot.conduct.ticks as f32).ok()
    };
    let stretch = crate::script::given_vector(sample("sizes")?).ok()?;
    let opacity = capsule_script::convert::number(&sample("opacities")?).ok()?;
    shot.look.stretch = stretch;
    shot.look.opacity = opacity.clamp(0., 1.);
    Some(())
}
