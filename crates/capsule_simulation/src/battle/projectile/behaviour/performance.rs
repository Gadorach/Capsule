use std::sync::Arc;

use glam::Vec3;
use rhai::{Dynamic, ImmutableString};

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
        has_surroundings: bool,
    ) -> Result<Projectile, ScriptError> {
        if projectile.conduct.behaviour.is_none() {
            fly(&mut projectile);
            projectile.send_runners();
            return Ok(projectile);
        }
        projectile.conduct.ticks += 1;
        // The pre-movement roster already ruled out opening these rings.
        // When any shot needs a snapshot, use the original owner and
        // passenger checks on both sides of flight.
        let waiting = !has_surroundings && projectile.sees_units() && projectile.waits_for_ally();
        let mut projectile = self.perform(projectile, |stage, behaviour| {
            if !waiting {
                stage.follow_transitions(behaviour)?;
            }
            fly(stage.scope.projectile_mut());
            if !waiting {
                stage.follow_transitions(behaviour)?;
                if let Some(phase) = stage.phase(behaviour)
                    && !(stage.engine.native_updates && stage.tick_stock(phase).is_some())
                {
                    phase.tick.apply(stage.engine, stage.scope)?;
                }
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
            Stock::WaitingRings => false,
            Stock::Swelling | Stock::FloatingBomb | Stock::FallingBomb => true,
            Stock::GroundBlast => {
                let next = self.blast_time()?;
                let extra = shot.extra.as_map_ref().ok()?;
                let end = capsule_script::convert::number(extra.get("ticks")?).ok()?;
                // The transition still runs in Rhai at the end of the track.
                crate::script::difference(next, end) < -f32::EPSILON
            }
            Stock::ScatterFlight => {
                !(shot.has_struck
                    || shot.has_met_wall
                    || shot.is_outside
                    || shot.is_swallowed
                    || shot.is_over())
            }
            Stock::ScatterShrink => shot.size() >= 0.001,
            Stock::Shown | Stock::HeldFlame | Stock::Flame => {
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

    fn blast_time(&self) -> Option<f32> {
        let time = self.scope.own().get("time")?.as_float().ok()?;
        let extra = self.scope.projectile().extra.as_map_ref().ok()?;
        Some(
            time + if extra.contains_key("keeps_unit_time") {
                self.scope.unit().tempo
            } else {
                1.
            },
        )
    }

    // Entry still samples the piece's private RNG. Keep both transition
    // passes, including collisions on the very tick the piece starts fading.
    fn tick_stock(&mut self, phase: &CompiledPhase) -> Option<()> {
        match phase.stock? {
            Stock::Flame => {
                let shot = self.scope.projectile_mut();
                shot.look.opacity = opacity_track(shot, shot.conduct.ticks as f32)?;
                Some(())
            }
            Stock::Shown => {
                let shot = self.scope.projectile_mut();
                let (stretch, opacity) = tracks(shot, shot.conduct.ticks as f32)?;
                shot.look.stretch = stretch;
                shot.look.opacity = opacity;
                Some(())
            }
            Stock::GroundBlast => {
                let shot = self.scope.projectile();
                let time = if shot.conduct.ticks == 0 {
                    self.scope.own().get("time")?.as_float().ok()?
                } else {
                    self.blast_time()?
                };
                let size = self.scope.own().get("size")?.clone().try_cast::<Vec3>()?;
                let (stretch, opacity) = tracks(shot, time)?;
                *self.scope.own_mut().get_mut("time")? = time.into();
                let shot = self.scope.projectile_mut();
                shot.look.stretch = stretch * size;
                shot.look.opacity = opacity;
                Some(())
            }
            Stock::Swelling => {
                let initial = self.scope.own().get("size")?.as_float().ok()?;
                let shot = self.scope.projectile_mut();
                let size = swelling(&shot.extra, initial, shot.ticks)?;
                shot.resize(size);
                shot.look.shift = Vec3::ZERO;
                Some(())
            }
            Stock::HeldFlame => {
                // The random turn is picked by the entry script. Follow the
                // live joint in the same order as the field writers: a
                // degenerate height axis falls back to the new direction.
                let shot = self.scope.projectile_mut();
                let stretch = scale_track(shot, shot.conduct.ticks as f32)?;
                let definition = shot.definition()?;
                let offset = Vec3::from(definition.offset);
                let axis = definition.axis.map_or(Vec3::Z, Vec3::from);
                let height = definition.height_axis.map_or(Vec3::Y, Vec3::from);
                shot.position = shot.at_home(offset);
                shot.direction = shot.along_home(axis).normalize_or(shot.direction);
                shot.look.height = shot.along_home(height).normalize_or(shot.look.height);
                shot.look.stretch = stretch;
                Some(())
            }
            Stock::ScatterFlight => {
                let share = self.scope.own().get("share")?.as_float().ok()?;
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
            Stock::Wire => {
                // Only a renewed wire changes its bends or restarts the sound.
                let shot = self.scope.projectile();
                if shot.is_renewed {
                    return None;
                }
                let place = shot.at_home(shot.definition()?.offset.into());
                let extra = shot.extra.as_map_ref().ok()?;
                let clearance = extra.get("clearance")?.as_float().ok()?;
                let sound = extra.get("held_sound")?.as_immutable_string_ref().ok()?.clone();
                let height = self.scope.stage().floor(place, 0.) + clearance * shot.scale();
                drop(extra);
                *self.scope.own_mut().get_mut("height")? = height.into();
                let shot = self.scope.projectile_mut();
                shot.position = place;
                shot.sounds.push(crate::unit::UnitSound::Held(sound));
                Some(())
            }
            Stock::FloatingBomb => waiting_bomb(self.scope),
            Stock::FallingBomb => falling_bomb(self.scope),
            Stock::Keeper | Stock::WaitingRings => None,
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

// A falling bomb drops twice per tick except when steering. Commit only
// an unobstructed step. The full script handles impact, fuses, remaining
// pieces and sounds, starting from the untouched state.
fn falling_bomb(scope: &mut UnitScope) -> Option<()> {
    use crate::script::difference;
    let shot = scope.projectile();
    if shot.has_struck || shot.is_outside || shot.is_swallowed || shot.health()? < 1. {
        return None;
    }
    let extra = shot.extra.as_map_ref().ok()?;
    if i64::from(shot.conduct.ticks) > extra.get("ticks")?.as_int().ok()? {
        return None;
    }
    let tilt = (shot.look.turn.x + extra.get("tilt")?.as_float().ok()?).min(90.);
    let own = scope.own();
    let gap = shot.goal.map_or(shot.position, |target| target.centre) - shot.position;
    let follows = own.get("follows")?.as_bool().ok()?
        && shot.goal.is_some()
        && difference(
            gap.length() - shot.goal?.radius,
            extra.get("release")?.as_float().ok()?,
        ) > f32::EPSILON;
    let count = own.get("count")?.as_int().ok()?;
    let turns = follows && count <= 1;
    let mut level = own.get("level")?.clone().try_cast::<Vec3>()?;
    let count = if turns {
        level = crate::angle::turned_to(
            level.normalize_or_zero(),
            gap.with_y(0.),
            extra.get("turn")?.as_float().ok()?,
        ) * level.length();
        extra.get("period")?.as_int().ok()?
    } else {
        count.checked_sub(i64::from(follows))?
    };
    let drop_speed = own.get("drop")?.as_float().ok()?;
    let next = shot.position + level + Vec3::new(0., if turns { drop_speed } else { drop_speed * 2. }, 0.);
    let drop_speed = drop_speed + extra.get("gravity")?.as_float().ok()?;
    if !scope.stage().crossing(shot.position, next).is_unit() {
        return None;
    }
    drop(extra);
    let own = scope.own_mut();
    own.insert("is_lost".into(), Dynamic::FALSE);
    own.insert("is_late".into(), Dynamic::FALSE);
    own.insert("goes_on".into(), Dynamic::TRUE);
    own.insert("gap".into(), Dynamic::from(gap));
    own.insert("follows".into(), follows.into());
    own.insert("turns".into(), turns.into());
    own.insert("count".into(), count.into());
    own.insert("level".into(), Dynamic::from(level));
    own.insert("next".into(), Dynamic::from(next));
    own.insert("drop".into(), drop_speed.into());
    own.insert("obstacle".into(), Dynamic::UNIT);
    let shot = scope.projectile_mut();
    shot.look.turn = Vec3::new(tilt, 0., 0.);
    shot.position = next;
    Some(())
}

// Once struck or lit, the original script owns the fuse and explosion.
// Until then, remove last tick's bob before adding this tick's displacement
// so a pull can still move the resting position.
fn waiting_bomb(scope: &mut UnitScope) -> Option<()> {
    let shot = scope.projectile();
    let own = scope.own();
    let ticks = shot.conduct.ticks;
    let extra = shot.extra.as_map_ref().ok()?;
    if shot.has_struck
        || own.get("lit")?.as_int().ok()? != 0
        || i64::from(ticks) >= extra.get("ticks")?.as_int().ok()?
        || extra.get("lighting_ticks")?.as_int().ok()? < 0
    {
        return None;
    }
    let growing = extra.get("growing_ticks")?.as_int().ok()?;
    let period = extra.get("throbbing_ticks")?.as_int().ok()?;
    if growing <= 0 || period <= 0 {
        return None;
    }
    let size = own.get("size")?.as_float().ok()? * ((ticks as f32 + 1.) / growing as f32).min(1.);
    let share = (ticks as f32 / period as f32) % 2.;
    let team = own.get("team")?.as_float().ok()?;
    let frame = team
        + if crate::script::difference(share, 1.) > f32::EPSILON {
            2. - share
        } else {
            share
        };
    let place = shot.position - own.get("sway")?.clone().try_cast::<Vec3>()?;
    let angle = ticks as f32 * extra.get("sway_step")?.as_float().ok()?;
    let bob = extra.get("sway")?.as_float().ok()? * libm::sinf(angle.to_radians());
    let sway = Vec3::new(0., if own.get("bobs")?.as_bool().ok()? { bob } else { 0. }, 0.);
    let light = 0. * extra.get("glow")?.as_float().ok()?;
    drop(extra);
    let own = scope.own_mut();
    own.insert("place".into(), Dynamic::from(place));
    own.insert("sway".into(), Dynamic::from(sway));
    own.insert("light".into(), light.into());
    own.insert("bursts".into(), Dynamic::FALSE);
    let shot = scope.projectile_mut();
    shot.resize(size);
    shot.pieces.set_main_frame(frame);
    shot.position = place + sway;
    shot.look.glow = Vec3::splat(light);
    Some(())
}

// Read the presentation tracks by reference. Leave malformed tracks
// to the original assignments, including their errors and write order.
fn scale_track(shot: &Projectile, time: f32) -> Option<Vec3> {
    let extra = shot.extra.as_map_ref().ok()?;
    let keys = extra.get("sizes")?.as_array_ref().ok()?;
    crate::script::given_vector(crate::script::track(&keys, time).ok()?).ok()
}

fn opacity_track(shot: &Projectile, time: f32) -> Option<f32> {
    let extra = shot.extra.as_map_ref().ok()?;
    let keys = extra.get("opacities")?.as_array_ref().ok()?;
    let opacity = capsule_script::convert::number(&crate::script::track(&keys, time).ok()?).ok()?;
    Some(opacity.clamp(0., 1.))
}

fn tracks(shot: &Projectile, time: f32) -> Option<(Vec3, f32)> {
    Some((scale_track(shot, time)?, opacity_track(shot, time)?))
}

fn swelling(extra: &rhai::Dynamic, initial: f32, ticks: u32) -> Option<f32> {
    let extra = extra.as_map_ref().ok()?;
    let duration = extra.get("ticks")?.as_int().ok()?;
    if extra.contains_key("sway") || duration <= 0 {
        return None;
    }
    let share = (ticks as f32 / duration as f32).min(1.);
    let first = extra.get("first")?.as_float().ok()?;
    let last = extra.get("last")?.as_float().ok()?;
    Some(initial * (first + (last - first) * share))
}

#[cfg(test)]
#[test]
fn swelling_caps_the_size_and_leaves_sway_to_the_script() {
    let mut extra = rhai::Map::from([
        ("ticks".into(), 30_i64.into()),
        ("first".into(), 0.2_f32.into()),
        ("last".into(), 2_f32.into()),
    ]);
    let value = rhai::Dynamic::from_map(extra.clone());
    assert_eq!(swelling(&value, 3., 0), Some(0.6));
    assert_eq!(swelling(&value, 3., 30), Some(6.));
    assert_eq!(swelling(&value, 3., 90), Some(6.));
    extra.insert("sway".into(), rhai::Dynamic::UNIT);
    assert_eq!(swelling(&extra.into(), 3., 5), None);
}
