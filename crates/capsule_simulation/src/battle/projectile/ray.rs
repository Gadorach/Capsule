use capsule_content::definition::borg::combat::{ProjectileDefinition, RayDefinition};
use glam::{Affine3A, Vec3};

use super::departure::Departure;
use crate::battle::BattleUnit;

/// The line a projectile strikes along while it stays on its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ray {
    /// What its unit played when it shot.
    play: u32,
    /// What its unit did when it shot.
    act: u32,
    /// Whether its unit has let it go before the end of what it plays.
    is_let_go: bool,
    /// Place it starts from, or nothing for a joint of its unit.
    anchor: Option<Affine3A>,
    /// Place it goes to, if any.
    place: Option<Vec3>,
    /// Distance it reaches.
    length: f32,
    /// Ticks since its unit let it go.
    released_ticks: u32,
    /// Ticks it has spent disappearing.
    fading_ticks: u32,
    /// Ticks of its unit before it can hit again.
    rest: f32,
    /// Whether it strikes what it meets.
    pub(super) strikes: bool,
    /// Where it ends.
    pub(super) tip: Vec3,
    /// Where it ended a tick ago.
    pub(super) previous_tip: Vec3,
}

impl Ray {
    /// A ray that a unit shoots, or something it has shot, from its `anchor`.
    pub(super) fn new(definition: &RayDefinition, unit: &BattleUnit, anchor: Option<Affine3A>) -> Self {
        let state = unit.state();
        let share = definition.target_share.zip(state.known_target());
        let longest = definition.length.unwrap_or(unit.profile().borg.ranges.shot);
        Self {
            play: state.acting_layer().play,
            act: state.acting_layer().act,
            is_let_go: false,
            anchor,
            place: state.known_target().map(|target| target.point),
            length: share.map_or(longest, |(share, target)| {
                share
                    * if definition.shares_length {
                        longest
                    } else {
                        state.position.with_y(0.0).distance(target.point.with_y(0.0))
                    }
            }),
            released_ticks: 0,
            fading_ticks: 0,
            rest: 0.0,
            strikes: true,
            tip: Vec3::ZERO,
            previous_tip: Vec3::ZERO,
        }
    }

    /// Whether its unit goes on holding it, or has let it go too recently.
    pub(super) fn is_held(&mut self, definition: &RayDefinition, unit: &BattleUnit) -> bool {
        // What does not start from its unit lasts as long as it can.
        if self.anchor.is_some() {
            return true;
        }
        self.is_let_go |= unit.state().lets_go;
        if self.is_let_go {
            return false;
        }
        if unit.is_fighting() && unit.state().acting_layer().play == self.play {
            return true;
        }
        // What its unit does instead lets it go at once.
        self.released_ticks += 1;
        self.is_attacking(unit) && self.released_ticks <= definition.release_ticks
    }

    /// Whether it stays where it is because its unit lets it go, `left` being the ticks it can still last.
    pub(super) const fn rests(&self, definition: &RayDefinition, left: u32) -> bool {
        definition.rests_when_released && (self.released_ticks > 0 || left <= definition.release_ticks)
    }

    /// Share of its width it has after `ticks` ticks.
    pub(super) fn width(definition: &RayDefinition, ticks: u32) -> f32 {
        if definition.swell_ticks == 0 {
            share_of(ticks.max(1), definition.growth_ticks)
        } else {
            let shares = (0..=ticks).map(|tick| swelling(definition.swell_ticks, tick));
            shares.sum::<f32>().min(1.0)
        }
    }

    /// Share of its width it loses in the next tick of its end.
    pub(super) fn fade(&mut self, definition: &RayDefinition) -> f32 {
        self.fading_ticks += 1;
        match (definition.swell_ticks, self.fading_ticks) {
            (0, _) => share_of(1, definition.fading_ticks),
            // It is let go of before it starts to shrink.
            (_, 1) => 0.0,
            (swell_ticks, ticks) => swelling(swell_ticks, ticks - 2),
        }
    }

    /// Whether it can hit again, which it does once for each tick of its unit, whose `tempo` can be slower.
    pub(super) fn recovers(&mut self, tempo: f32) -> bool {
        self.rest -= tempo;
        let has_recovered = self.rest <= 0.0;
        if has_recovered {
            self.rest = 1.0;
        }
        has_recovered
    }

    /// Whether its unit goes on with the attack that shot it.
    pub(super) fn is_attacking(&self, unit: &BattleUnit) -> bool {
        unit.is_fighting() && unit.state().acting_layer().act == self.act
    }

    /// Follows its unit and its target, `ticks` being the ones since it was shot, and gives where it starts.
    pub(super) fn follow(
        &mut self,
        (definition, ray): (&ProjectileDefinition, &RayDefinition),
        unit: &BattleUnit,
        ticks: u32,
    ) -> Vec3 {
        let follow_ticks = ray.follow_ticks.unwrap_or(u32::MAX);
        if ticks < follow_ticks {
            let target = unit.state().known_target();
            self.place = target.map(|target| target.point).or(self.place);
        }
        let departure = Departure::new(definition, unit, self.anchor, self.place);
        let length = self.length * share_of(ticks.max(1), ray.reach_ticks);
        let way = departure.aimed.unwrap_or(departure.unaimed) * length;
        let origin = departure.origin;
        let straight = origin + way;
        self.tip = ray.sweep.map_or(straight, |sweep| {
            let turn = sweep.step * ticks.saturating_sub(follow_ticks) as f32;
            swept(origin, self.place.unwrap_or(straight), length, sweep.angle - turn)
        });
        if ticks == 0 {
            self.previous_tip = self.tip;
        }
        origin
    }
}

/// Share of a change that is made after some ticks, from 0 to 1.
pub(super) fn share_of(ticks: u32, duration: u32) -> f32 {
    if ticks >= duration {
        1.0
    } else {
        ticks as f32 / duration as f32
    }
}

/// Share of a width that a tick adds, as many ticks being left as there would be at the first pace.
fn swelling(ticks: u32, tick: u32) -> f32 {
    let left = ticks.saturating_sub(tick + 1);
    if left == 0 { 1.0 } else { 1.0 / left as f32 }
}

/// End of a ray that goes around the place above or under its `origin` that is as high as its target.
///
/// `angle` is the one under the horizon, in degrees.
fn swept(origin: Vec3, target: Vec3, length: f32, angle: f32) -> Vec3 {
    let level = (target - origin).with_y(0.0).normalize_or(Vec3::Z);
    let angle = angle.to_radians();
    let way = level * libm::cosf(angle) + Vec3::NEG_Y * libm::sinf(angle);
    origin.with_y(target.y) + way * length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sweep_goes_from_the_ground_up_through_its_target() {
        let (origin, target) = (Vec3::new(0.0, 400.0, 0.0), Vec3::new(500.0, 50.0, 0.0));
        let ends = [90.0, 0.0, -90.0].map(|angle| swept(origin, target, 1000.0, angle));
        assert!(ends[0].abs_diff_eq(Vec3::new(0.0, -950.0, 0.0), 0.01), "{ends:?}");
        assert!(
            ends[1].abs_diff_eq(Vec3::new(1000.0, 50.0, 0.0), 0.01),
            "{ends:?}"
        );
        assert!(ends[2].abs_diff_eq(Vec3::new(0.0, 1050.0, 0.0), 0.01), "{ends:?}");
    }

    #[test]
    fn a_ray_hits_again_at_the_tempo_of_its_unit() {
        let ray = Ray {
            play: 0,
            act: 0,
            is_let_go: false,
            anchor: None,
            place: None,
            length: 0.0,
            released_ticks: 0,
            fading_ticks: 0,
            rest: 0.0,
            strikes: true,
            tip: Vec3::ZERO,
            previous_tip: Vec3::ZERO,
        };
        let hits = |tempo| {
            let mut ray = ray;
            (0..8).filter(|_| ray.recovers(tempo)).count()
        };
        assert_eq!([0.5, 1.0, 1.25].map(hits), [4, 8, 8]);
    }

    #[test]
    fn a_ray_swells_faster_and_faster() {
        let shares = [0, 1, 18].map(|tick| swelling(20, tick));
        assert_eq!(shares, [1.0 / 19.0, 1.0 / 18.0, 1.0]);
    }
}
