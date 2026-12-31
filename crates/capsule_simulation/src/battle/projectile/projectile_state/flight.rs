use std::sync::Arc;

use capsule_content::definition::behaviour::EndCause;
use capsule_content::definition::borg::combat::{
    HomingDefinition, LobDefinition, ProjectileDefinition, PullDefinition, PulledEnd, RayDefinition,
};
use glam::Vec3;

use super::Projectile;
use crate::angle::turned_to;
use crate::arena::{Arena, Crossing, Obstruction};
use crate::battle::BattleUnit;
use crate::battle::projectile::ProjectileSight;
use crate::battle::projectile::projectile_phase::ProjectilePhase;
use crate::battle::projectile::pull::Pull;
use crate::battle::projectile::ray::Ray;
use crate::unit::{Aimable, SwingClock, UnitSound};

/// Share of its width that a beam keeps after each tick when it fades.
const FADING: f32 = 0.9;
/// Width under which a beam that fades is gone.
const FAINTEST: f32 = 0.05;

/// The way to a target, when a projectile turns to it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    way: Vec3,
    /// Largest change of direction, in degrees.
    limit: f32,
}

/// How a projectile goes on at each tick.
impl Projectile {
    pub(super) fn follow_swing(&mut self) {
        let clock = SwingClock::Ticks(self.ticks - self.swing_start);
        self.swing.follow(self.profile.swing(&self.swing.name), clock);
    }

    /// Whether the unit that shot it is not there any more, or is another borg.
    fn has_lost(&self, owner: &BattleUnit) -> bool {
        owner.state().is_gone || !Arc::ptr_eq(owner.profile(), &self.profile)
    }

    /// Starts a tick, `owner` being the unit that shot it and `target` the place it follows.
    pub(in crate::battle) fn start_tick(&mut self, owner: &mut BattleUnit, target: Option<Aimable>) {
        let profile = Arc::clone(&self.profile);
        let definition = profile.borg.projectiles.get(self.name.as_str());
        let outlives_owner = definition.is_some_and(|definition| definition.outlives_owner);
        // A ray fades once its unit is gone.
        self.is_abandoned = self.has_lost(owner);
        if !outlives_owner && self.ray.is_none() && self.is_abandoned {
            self.vanish();
            return;
        }
        self.ticks += 1;
        self.follow_swing();
        self.settle();
        let answers = definition.and_then(|definition| definition.answers.as_deref());
        self.is_called = self.conduct.hears_calls() && answers.is_some_and(|name| owner.answer(name));
        self.previous_home = std::mem::replace(&mut self.home, owner.pose().joint(self.joint));
        self.goal = target;
        self.has_met_wall = false;
        self.is_outside = false;
        if let Some(definition) = definition.filter(|_| self.is_destroyed()) {
            let remains = self.remains(self.position, &definition.ends_as);
            self.finish(EndCause::Health, ProjectilePhase::Gone, remains);
        }
        let repeated = definition.and_then(|it| Some((it.sound.as_ref()?, it.sound_period?)));
        if let Some((sound, _)) = repeated.filter(|&(_, period)| self.ticks.is_multiple_of(period)) {
            self.sounds.push(UnitSound::far(sound.clone()));
        }
        self.hold_sound(definition);
        if let Some((definition, ray)) = definition.and_then(|it| Some((it, it.ray.as_ref()?))) {
            self.stay(definition, ray, owner);
        }
    }

    /// Learns what pulls the projectiles now.
    pub(in crate::battle) fn notice(&mut self, pulls: &[Pull]) {
        let is_among = pulls.iter().any(|pull| pull.number == self.number);
        self.is_replaced = self.is_pulling && !is_among;
    }

    /// Goes to all that pulls it, and tells whether it has arrived at one of the places.
    fn come(&mut self, pulls: &[Pull]) -> bool {
        let Some(first) = pulls.first() else {
            return false;
        };
        let place = self.position;
        if pulls
            .iter()
            .any(|pull| pull.place.distance(place) <= pull.definition.reach)
        {
            return true;
        }
        let PullDefinition { gain, most, .. } = first.definition;
        self.pull_speed = (self.pull_speed + gain).min(most);
        let ways = pulls.iter().map(|pull| (pull.place - place).normalize_or_zero());
        self.position += ways.sum::<Vec3>() * self.pull_speed;
        false
    }

    /// Goes to what pulls it once its behaviour has moved it instead of its flight.
    pub(in crate::battle::projectile) fn follow_pulls_when_still(&mut self, pulls: &[Pull]) {
        let profile = Arc::clone(&self.profile);
        let definition = profile.borg.projectiles.get(self.name.as_str());
        if let Some(definition) = definition.filter(|_| self.is_still && !self.is_gone()) {
            self.follow_pulls(definition, pulls);
        }
    }

    /// Goes to what pulls it, if something does, and tells whether it has come there, where it ends.
    fn follow_pulls(&mut self, definition: &ProjectileDefinition, pulls: &[Pull]) -> bool {
        let is_pulled = definition.is_pulled && self.conduct.is_pulled(self.is_still);
        self.is_swallowed = is_pulled && self.come(pulls);
        if self.is_swallowed {
            let remains = match definition.once_pulled {
                PulledEnd::Vanishes => Vec::new(),
                PulledEnd::Bursts => self.remains(self.position, &definition.bursts_into),
                PulledEnd::Ends => self.remains(self.position, &definition.ends_as),
            };
            self.finish(EndCause::Pull, ProjectilePhase::Arriving, remains);
        }
        self.is_swallowed
    }

    /// Goes on with the sound it makes as long as it flies or stays on its unit.
    fn hold_sound(&mut self, definition: Option<&ProjectileDefinition>) {
        let is_flying = self.phase == ProjectilePhase::Flying;
        let definition = definition.filter(|definition| is_flying && self.ticks > definition.silent_ticks);
        let sound = definition.and_then(|definition| definition.held_sound.as_deref());
        self.sounds
            .extend(sound.map(|sound| UnitSound::Held(sound.into())));
    }

    /// Moves it for one tick, `target` being the place it follows and `pulls` what pulls the projectiles.
    pub(in crate::battle) fn advance(&mut self, arena: &Arena, target: Option<Aimable>, pulls: &[Pull]) {
        if self.ray.is_some() {
            return;
        }
        let profile = Arc::clone(&self.profile);
        let Some(definition) = profile.borg.projectiles.get(self.name.as_str()) else {
            self.vanish();
            return;
        };
        match self.phase {
            ProjectilePhase::Flying if self.is_still => {
                self.alter();
                let obstruction = arena.obstruction(self.position, self.position);
                self.is_outside = obstruction == Some(Obstruction::Limits);
            }
            ProjectilePhase::Flying => {
                let turn = definition.homing.and_then(|homing| self.follow(&homing, target));
                match &definition.lob {
                    Some(lob) => self.fall(lob, turn),
                    None => {
                        if let Some(turn) = turn {
                            self.direction = turned_to(self.direction, turn.way, turn.limit);
                        }
                        if definition.accelerates_first {
                            self.accelerate(definition);
                        }
                        self.go_on(definition);
                    }
                }
                if definition.beam.is_none() {
                    self.alter();
                }
                if definition.height_axis.is_some() {
                    self.look.height = self.look.axes(self.direction).y_axis;
                }
                if !self.follow_pulls(definition, pulls) {
                    self.meet(arena, definition);
                }
            }
            ProjectilePhase::Arriving => {
                self.shape.length -= self.speed;
                if self.shape.length <= 0.0 {
                    self.phase = ProjectilePhase::Gone;
                }
            }
            ProjectilePhase::Fading => {
                self.go_on(definition);
                self.shape.width *= FADING;
                if self.shape.width <= FAINTEST {
                    self.phase = ProjectilePhase::Gone;
                }
            }
            ProjectilePhase::Gone => {}
        }
    }

    /// Changes for one tick as the fields it has gone through make it do.
    fn alter(&mut self) {
        if let Some(size) = self.alteration.next_size(self.shape.width) {
            self.shape.width = size;
        }
        if let Some((speed, share)) = self.alteration.next_speed(self.speed) {
            self.speed = speed;
            self.maximum_speed = self.maximum_speed.map(|maximum| maximum * share);
            if let Some(lob) = &mut self.lob {
                lob.weigh(share);
            }
        }
    }

    /// Stays on its unit for one tick, or disappears once the unit has let it go.
    pub(super) fn stay(
        &mut self,
        definition: &ProjectileDefinition,
        ray: &RayDefinition,
        owner: &BattleUnit,
    ) {
        let Some(state) = &mut self.ray else {
            return;
        };
        let can_last = self.phase == ProjectilePhase::Flying && self.ticks < definition.lifetime;
        let is_held = can_last && state.is_held(ray, owner);
        let follows = is_held || ray.strikes_when_fading && state.is_attacking(owner);
        let share = Ray::width(ray, self.ticks);
        let recovers = follows && ray.repeats && state.recovers(owner.state().tempo);
        state.strikes = follows && (ray.swell_ticks == 0 || share >= 1.0) && (recovers || !ray.repeats);
        state.previous_tip = state.tip;
        if follows && !state.rests(ray, definition.lifetime.saturating_sub(self.ticks)) {
            self.position = state.follow((definition, ray), owner, self.ticks);
            self.direction = (state.tip - self.position).normalize_or(self.direction);
        }
        if recovers {
            self.swing.renew();
        }
        let full_width = definition.size * self.scale;
        if is_held {
            self.shape.width = full_width * share;
            return;
        }
        self.phase = ProjectilePhase::Fading;
        self.shape.width -= full_width * state.fade(ray);
        if self.shape.width <= 0.0 || ray.strikes_when_fading && !follows {
            self.phase = ProjectilePhase::Gone;
        }
    }

    fn go_on(&mut self, definition: &ProjectileDefinition) {
        self.position += self.direction * self.speed;
        if !definition.accelerates_first {
            self.accelerate(definition);
        }
        self.stretch(definition);
    }

    fn accelerate(&mut self, definition: &ProjectileDefinition) {
        self.speed = accelerated(self.speed, definition, self.maximum_speed.unwrap_or(f32::MAX));
    }

    fn stretch(&mut self, definition: &ProjectileDefinition) {
        if let Some(beam) = &definition.beam {
            self.shape.length = self.origin.distance(self.position).min(beam.length);
        }
    }

    /// Ends its flight when something is in the way or when it has lasted too long.
    fn meet(&mut self, arena: &Arena, definition: &ProjectileDefinition) {
        let obstruction = arena.obstruction(self.previous, self.position);
        let obstruction = obstruction
            .filter(|obstruction| !definition.crosses_walls || *obstruction == Obstruction::Limits);
        self.has_met_wall = matches!(obstruction, Some(Obstruction::Stage(_)));
        self.is_outside = obstruction == Some(Obstruction::Limits);
        match obstruction {
            Some(Obstruction::Stage(Crossing { place, normal, .. })) => {
                self.position = place;
                self.sights.push(ProjectileSight::Wall { place, normal });
                let remains = self.remains(place, &definition.bursts_into);
                self.finish(EndCause::Walls, ProjectilePhase::Arriving, remains);
            }
            Some(Obstruction::Limits) => self.finish(EndCause::Limits, ProjectilePhase::Fading, Vec::new()),
            None if self.is_over() => {
                let remains = self.remains(self.position, &definition.ends_as);
                self.finish(EndCause::Time, ProjectilePhase::Fading, remains);
            }
            None => {}
        }
    }

    /// Falls for one tick, `turn` being the way to its target when it turns to it.
    fn fall(&mut self, definition: &LobDefinition, turn: Option<Turn>) {
        let Some(lob) = &mut self.lob else {
            return;
        };
        if self.target.is_none() {
            lob.hasten(definition.unaimed_gain);
        }
        if let Some(turn) = turn {
            let level = lob.velocity.with_y(0.0);
            let turned = turned_to(level.normalize_or_zero(), turn.way.with_y(0.0), turn.limit);
            lob.velocity = (turned * level.length()).with_y(lob.velocity.y);
        }
        let level = lob.velocity.with_y(0.0);
        if let Some(turn) = turn {
            lob.reach(definition, turn.way - level);
        }
        self.position += level + Vec3::Y * lob.fall(self.speed);
        self.direction = lob.velocity.normalize_or(self.direction);
    }

    /// Looks where its target is, and gives the way to it when it is time to turn.
    fn follow(&mut self, homing: &HomingDefinition, target: Option<Aimable>) -> Option<Turn> {
        let Some(target) = target else {
            self.target = None;
            return None;
        };
        let way = target.centre + self.target_offset - self.position;
        let is_past = !homing.turns_back && way.dot(self.direction) < 0.0;
        let gap = if homing.releases_at_surface {
            target.centre.distance(self.position) - target.radius
        } else {
            way.length()
        };
        if is_past || gap <= homing.release_distance {
            self.target = None;
            return None;
        }
        let first = homing.delay.max(1);
        let is_time = self.ticks >= first && (self.ticks - first).is_multiple_of(homing.period);
        is_time.then_some(Turn {
            way,
            limit: homing.turn,
        })
    }
}

/// The speed after another tick of something that never goes faster than `maximum`, or only just once it reaches it.
fn accelerated(speed: f32, definition: &ProjectileDefinition, maximum: f32) -> f32 {
    let next = speed + definition.acceleration;
    if definition.overshoots && speed < maximum {
        next
    } else {
        next.min(maximum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_overshoots_goes_beyond_its_fastest_speed_for_a_tick() {
        let speeds = |overshoots| {
            let definition = ProjectileDefinition {
                acceleration: 4.0,
                overshoots,
                ..ProjectileDefinition::straight(3.0, 1, String::new())
            };
            let speeds =
                std::iter::successors(Some(3.0), |&speed| Some(accelerated(speed, &definition, 10.0)));
            speeds.take(4).collect::<Vec<_>>()
        };
        assert_eq!(speeds(false), [3.0, 7.0, 10.0, 10.0]);
        assert_eq!(speeds(true), [3.0, 7.0, 11.0, 10.0]);
    }
}
