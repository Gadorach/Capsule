use capsule_content::definition::GroundTiltDefinition;
use capsule_content::definition::borg::BodyDefinition;
use glam::{Vec2, Vec3};

use super::{BodyMotion, Carrier, CarrierId, Ride, UnitState};
use crate::arena::{Arena, FloorSearch};

impl BodyMotion<'_> {
    /// Leans the body of a unit with the ground its four corners rest on or with what carries it, and straightens it in the air.
    pub(crate) fn lean(&self, unit: &mut UnitState, rules: GroundTiltDefinition) {
        let Some([side, ahead]) = self.body.support else {
            return;
        };
        let lean = match unit.ride {
            Some(ride) => lean_along(unit, self.top_of(ride, unit.position)),
            None if unit.grounded => ground_lean(unit, self.arena, self.body, Vec2::new(side, ahead)),
            None => Vec2::ZERO,
        };
        let limit = Vec2::splat(rules.limit);
        let step = Vec2::splat(rules.speed);
        let now = Vec2::new(unit.roll, unit.pitch);
        let next = now + (lean.clamp(-limit, limit) - now).clamp(-step, step);
        (unit.roll, unit.pitch) = next.into();
    }

    /// Direction the top of something that carries faces under a place.
    fn top_of(&self, ride: Ride, place: Vec3) -> Vec3 {
        let solids = self.arena.standing().iter();
        let solids = solids.flat_map(|solid| Ride::over(CarrierId::Solid(solid.number), &solid.platforms));
        let mut platforms = solids.chain(self.carriers.iter().flat_map(Carrier::platforms));
        let platform = platforms.find(|&(here, _)| here == ride);
        let normal = platform.and_then(|(_, platform)| platform.normal_at(place.x, place.z));
        normal.unwrap_or(Vec3::Y)
    }
}

/// How something level leans to the side and ahead of a unit when it faces another direction than up, in degrees.
fn lean_along(unit: &UnitState, normal: Vec3) -> Vec2 {
    let normal = unit.placement().inverse().transform_vector3(normal);
    let roll = libm::atan2f(-normal.x, normal.y);
    let pitch = -libm::atan2f(normal.z, normal.truncate().length());
    Vec2::new(roll, pitch).map(f32::to_degrees)
}

/// How the ground under a unit leans to its side and ahead, in degrees, unless it is broken.
fn ground_lean(unit: &UnitState, arena: &Arena, body: &BodyDefinition, support: Vec2) -> Vec2 {
    let placement = unit.placement();
    let feet = unit.position.y - unit.last_movement.y;
    let corner = |side: f32, ahead: f32| {
        let corner = placement.transform_point3(Vec3::new(support.x * side, 0.0, support.y * ahead));
        let floor = arena.floor_for(FloorSearch {
            place: corner,
            reach: body.height,
            feet,
            descent: (feet - unit.feet_lift - corner.y).max(0.0),
        });
        corner.with_y(floor.height)
    };
    let [front, back] = [1.0, -1.0].map(|ahead| [corner(1.0, ahead), corner(-1.0, ahead)]);
    let edges = [
        [front[0], front[1]],
        [back[0], back[1]],
        [front[0], back[0]],
        [front[1], back[1]],
    ];
    if edges
        .iter()
        .any(|[high, low]| (high.y - low.y).abs() >= body.height)
    {
        return Vec2::ZERO;
    }
    let [front, back, right, left] = edges.map(|[high, low]| {
        let way = high - low;
        libm::atan2f(way.y, way.with_y(0.0).length()).to_degrees()
    });
    Vec2::new(front.midpoint(back), right.midpoint(left))
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::CarryRule;

    use capsule_content::definition::borg::combat::{Shape, Volume};
    use glam::{Affine3A, Quat};

    use super::*;
    use crate::angle::Heading;
    use crate::arena::StandingPlatform;
    use crate::arena::test_arena::slope;
    use crate::unit::UnitId;

    const RULES: GroundTiltDefinition = GroundTiltDefinition {
        limit: 30.0,
        speed: 5.0,
    };

    const BODY: BodyDefinition = BodyDefinition {
        scale: 1.0,
        sizes: None,
        height: 60.0,
        bulk: 1.0,
        hip_height: 0.0,
        ankle_height: 0.0,
        width: 40.0,
        centre_height: 30.0,
        head_joint: None,
        trunk_joint: None,
        middle_joint: None,
        foot_radius: 20.0,
        foot_height: 0.0,
        step_height: 10.0,
        weight: 100.0,
        maximum_slope: 50.0,
        edge_slope: 30.0,
        support: Some([50.0, 50.0]),
        carries: CarryRule::Large,
    };

    /// What the first unit moves on, among the others.
    fn motion<'a>(arena: &'a Arena, carriers: &'a [Carrier]) -> BodyMotion<'a> {
        BodyMotion {
            arena,
            body: &BODY,
            unit: UnitId(0),
            carriers,
            terminal_speed: 0.0,
            limits: None,
            steering: Heading::default(),
            feet_lift: 0.0,
            steep_slope_slowdown: 1.0,
        }
    }

    /// The roll and the pitch of a unit after some ticks.
    fn lean(unit: &mut UnitState, arena: &Arena, ticks: u32) -> [f32; 2] {
        for _ in 0..ticks {
            motion(arena, &[]).lean(unit, RULES);
        }
        [unit.roll, unit.pitch].map(f32::round)
    }

    fn unit(facing: f32) -> UnitState {
        UnitState {
            facing: Heading::from_degrees(facing),
            grounded: true,
            size: BODY.scale,
            ..UnitState::default()
        }
    }

    #[test]
    fn a_body_leans_little_by_little_with_the_ground() {
        let quarter = libm::tanf(10.0_f32.to_radians());
        let arena = slope(0.0, quarter);
        let mut ahead = unit(0.0);
        assert_eq!(lean(&mut ahead, &arena, 1), [0.0, 5.0]);
        assert_eq!(lean(&mut ahead, &arena, 5), [0.0, 10.0]);
        assert_eq!(lean(&mut unit(180.0), &arena, 6), [0.0, -10.0]);
        assert_eq!(lean(&mut unit(0.0), &slope(quarter, 0.0), 6), [10.0, 0.0]);
        ahead.grounded = false;
        assert_eq!(lean(&mut ahead, &arena, 1), [0.0, 5.0]);
        assert_eq!(lean(&mut ahead, &arena, 1), [0.0, 0.0]);
    }

    #[test]
    fn a_body_leans_with_what_carries_it() {
        let volume = Volume {
            joint: None,
            centre: [0.0; 3],
            shape: Shape::Cylinder {
                half_height: 10.0,
                radius: 50.0,
            },
        };
        let falls_ahead = Affine3A::from_quat(Quat::from_rotation_x(10.0_f32.to_radians()));
        let top = StandingPlatform::new(&volume, &falls_ahead, 1.0);
        let carrier = CarrierId::Unit(UnitId(1));
        let carriers = [Carrier::new(carrier, [[top.clone(), top]].into_iter()).expect("a top")];
        let arena = slope(0.0, 0.0);
        let leans = [0.0, 90.0, 180.0].map(|facing| {
            let mut unit = UnitState {
                ride: Some(Ride { carrier, platform: 0 }),
                ..unit(facing)
            };
            for _ in 0..3 {
                motion(&arena, &carriers).lean(&mut unit, RULES);
            }
            [unit.roll, unit.pitch].map(f32::round)
        });
        assert_eq!(leans, [[0.0, -10.0], [10.0, 0.0], [0.0, 10.0]]);
    }

    #[test]
    fn a_body_leans_no_more_than_the_limit_and_not_at_all_on_broken_ground() {
        assert_eq!(lean(&mut unit(0.0), &slope(0.0, 0.59), 20), [0.0, 30.0]);
        assert_eq!(lean(&mut unit(0.0), &slope(0.0, 0.7), 20), [0.0, 0.0]);
    }
}
