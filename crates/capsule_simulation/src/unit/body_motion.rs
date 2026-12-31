use capsule_content::definition::borg::{BodyDefinition, SpeedLimits};
use glam::Vec3;

use super::standing_point::StandingPoint;
use super::{Carrier, CarrierId, Ride, UnitId, UnitState};
use crate::angle::Heading;
use crate::arena::{Arena, FloorPoint, FloorSearch};

/// Rise in a tick under which a unit that keeps to the ground does not leave it.
const SMALLEST_RISE: f32 = 1e-3;

/// Moves the body of a unit between the sides of the arena, over its floor and under its top.
///
/// The walls and the ceilings only stop it once every body has moved.
pub(crate) struct BodyMotion<'a> {
    pub(crate) arena: &'a Arena,
    pub(crate) body: &'a BodyDefinition,
    pub(crate) unit: UnitId,
    /// The units it can stand on.
    pub(crate) carriers: &'a [Carrier],
    /// Lowest vertical speed.
    pub(crate) terminal_speed: f32,
    /// Fastest moves of what the unit does, if it has any.
    pub(crate) limits: Option<SpeedLimits>,
    /// Direction of the drift.
    pub(crate) steering: Heading,
    /// How high over the place of the unit its feet are.
    pub(crate) feet_lift: f32,
    /// Share of the speeds a unit keeps when it touches a slope it cannot land on.
    pub(crate) steep_slope_slowdown: f32,
}

impl BodyMotion<'_> {
    /// Moves a unit for one tick.
    pub(crate) fn advance(&self, unit: &mut UnitState) {
        if !unit.stays_put {
            self.follow_speeds(unit);
            return;
        }
        let kept = (unit.speed, unit.vertical_speed, unit.momentum);
        let changes = (unit.acceleration, unit.gravity, unit.drift);
        (unit.speed, unit.vertical_speed, unit.momentum) = Default::default();
        (unit.acceleration, unit.gravity, unit.drift) = Default::default();
        self.follow_speeds(unit);
        (unit.speed, unit.vertical_speed, unit.momentum) = kept;
        (unit.acceleration, unit.gravity, unit.drift) = changes;
    }

    /// Moves a unit by its speeds, which change after that.
    fn follow_speeds(&self, unit: &mut UnitState) {
        unit.rebound = None;
        let start = unit.position;
        let feet = unit.feet().y;
        unit.feet_lift = self.feet_lift;
        unit.momentum *= unit.glide;
        unit.follow_clip();
        let movement = (unit.heading.vector() * unit.speed + self.steering.vector() * unit.drift)
            * unit.tempo
            * unit.stride
            + unit.momentum
            + std::mem::take(&mut unit.clip_step);
        if unit.flies {
            self.fly(unit, movement, feet);
        } else if unit.keeps_ground && unit.grounded && !unit.outside_push.lifts {
            let ride = unit.ride;
            self.walk(unit, movement, feet);
            if !unit.grounded {
                unit.position = start;
                unit.ride = ride;
                unit.floor_gap = 0.0;
                unit.grounded = true;
            }
        } else {
            self.walk(unit, movement, feet);
        }
        unit.last_movement = unit.position - start;
        unit.speed = (unit.speed + unit.acceleration * unit.tempo).max(0.0);
        if let Some(limits) = self.limits {
            if unit.acceleration > 0.0 {
                unit.speed = unit.speed.min(limits.speed);
            }
            unit.vertical_speed = unit.vertical_speed.min(limits.rise);
        }
        if unit.grounded {
            unit.floor_ticks += 1;
            unit.air_ticks = 0;
        } else {
            unit.air_ticks += 1;
            unit.floor_ticks = 0;
        }
    }

    fn walk(&self, unit: &mut UnitState, movement: Vec3, feet: f32) {
        let start = unit.position;
        let floor = self.standing_point(unit, start, feet).floor;
        let movement = movement.with_y(0.0);
        let along_slope =
            movement.reject_from_normalized(floor.normal).normalize_or_zero() * movement.length();
        let end = self.place_between_sides(unit, along_slope.with_y(0.0));
        let StandingPoint { floor, ride, .. } = self.standing_point(unit, end, feet);
        let rise = floor.height - start.y;
        let is_same_ride = ride.is_some() && ride == unit.ride;
        if rise > self.body.step_height && !is_same_ride {
            return;
        }
        unit.grounded = -rise <= self.body.step_height && !unit.outside_push.lifts;
        unit.ride = ride.filter(|_| unit.grounded);
        unit.floor_gap = if unit.grounded { 0.0 } else { (-rise).max(0.0) };
        unit.position = if unit.grounded {
            end.with_y(floor.height)
        } else {
            end
        };
        if unit.grounded && unit.vertical_speed > 0.0 {
            Self::hop(unit);
        }
    }

    /// Lifts a unit that rises without leaving the ground, which brings it back at the start of each tick.
    ///
    /// It touches the floor again once it no longer rises, or hardly does.
    fn hop(unit: &mut UnitState) {
        let rise = unit.vertical_speed * unit.tempo * unit.stride;
        unit.grounded = rise < SMALLEST_RISE;
        unit.position.y += rise;
        unit.vertical_speed += unit.gravity * unit.tempo;
    }

    /// Lands a unit in the air whose new pose has put its feet under a floor, unless it was going away from it.
    pub(crate) fn land_in_pose(&self, unit: &mut UnitState) {
        if !unit.flies || unit.grounded {
            return;
        }
        let Some(floor) = self.floor_over_feet(unit, unit.feet().y) else {
            return;
        };
        if unit.last_movement.dot(floor.normal) <= 0.0 {
            unit.position.y = floor.height - self.feet_lift;
            unit.grounded = true;
        }
    }

    /// The floor a unit can stand on that its feet, that were at the height `feet`, are under in its new pose.
    fn floor_over_feet(&self, unit: &UnitState, feet: f32) -> Option<FloorPoint> {
        let StandingPoint { floor, .. } = self.standing_point(unit, unit.position, feet);
        let is_over = floor.height - self.feet_lift > unit.position.y;
        (is_over && Self::slope(floor) <= unit.slope_limit).then_some(floor)
    }

    /// Moves a unit that lands once its feet, that were at the height `feet`, are on a floor it can stand on.
    fn fly(&self, unit: &mut UnitState, movement: Vec3, feet: f32) {
        let start = unit.position;
        // Its new pose can have put its feet under the floor, which takes them back before the unit moves.
        if let Some(floor) = self.floor_over_feet(unit, feet) {
            unit.position.y = floor.height - self.feet_lift;
        }
        let rise = Vec3::Y * unit.vertical_speed * unit.tempo * unit.stride;
        let mut end = self.place_between_sides(unit, movement + rise);
        let highest = self.arena.top() - self.body.height;
        if unit.vertical_speed > 0.0 && end.y > highest {
            end.y = highest.max(start.y);
            unit.vertical_speed = 0.0;
        }
        unit.grounded = false;
        unit.vertical_speed = (unit.vertical_speed + unit.gravity * unit.tempo).max(self.terminal_speed);

        let StandingPoint { floor, reach, ride } = self.standing_point(unit, end, feet);
        let landing = floor.height - unit.feet_lift;
        let comes_down = (end - start).dot(floor.normal) <= 0.0;
        if landing + reach >= end.y && comes_down {
            if Self::slope(floor) > unit.slope_limit {
                end += floor.normal * (floor.height - end.y) * floor.normal.y;
                unit.speed *= self.steep_slope_slowdown;
                unit.vertical_speed *= self.steep_slope_slowdown;
            } else {
                end.y = landing;
                unit.grounded = true;
            }
        }
        unit.ride = ride.filter(|_| unit.grounded);
        unit.floor_gap = (end.y - landing).max(0.0);
        unit.position = end;
    }

    /// Angle of a floor with the horizontal, in degrees.
    fn slope(floor: FloorPoint) -> f32 {
        libm::acosf(floor.normal.y.clamp(-1.0, 1.0)).to_degrees()
    }

    /// What a unit stands on or falls to once it is at a place.
    ///
    /// Its feet were at the height `feet` a tick ago.
    fn standing_point(&self, unit: &UnitState, place: Vec3, feet: f32) -> StandingPoint {
        let search = FloorSearch {
            place,
            reach: self.body.height,
            feet,
            descent: (feet - unit.feet_lift - place.y).max(0.0),
        };
        let stage = StandingPoint::stage(self.arena.floor_for(search));
        let Some(footing) = self.body.footing() else {
            return stage;
        };
        let solids = self.arena.standing().iter();
        let solids = solids.filter_map(|solid| {
            let platforms = (CarrierId::Solid(solid.number), solid.platforms.as_slice());
            Ride::on(platforms, unit.ride, place, feet)
        });
        let carriers = self.carriers.iter();
        let carriers = carriers.filter_map(|carrier| carrier.under((self.unit, unit.ride), place, feet));
        let highest = solids
            .chain(carriers)
            .max_by(|(first, _), (second, _)| first.total_cmp(second));
        match highest.map(|(height, ride)| (height + footing, ride)) {
            Some((height, ride)) if height > stage.floor.height => StandingPoint {
                floor: FloorPoint {
                    height,
                    normal: Vec3::Y,
                },
                reach: self.body.sinking(),
                ride: Some(ride),
            },
            _ => stage,
        }
    }

    /// The end of a movement, or the nearest place between the sides of the stage, which send the unit back.
    fn place_between_sides(&self, unit: &mut UnitState, movement: Vec3) -> Vec3 {
        let end = unit.position + movement;
        unit.rebound = self.arena.rebound(end, unit.heading);
        self.arena.inside(end)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::StageBounds;
    use capsule_content::definition::borg::CarryRule;
    use capsule_content::definition::borg::combat::{Shape, Volume};
    use capsule_model::collision::{CollisionMesh, CollisionTriangle};

    use super::*;
    use crate::arena::{ArenaMargins, ArenaSurfaces, StandingPlatform, StandingSolid};

    const SIZE: f32 = 1000.0;
    const BODY: BodyDefinition = BodyDefinition {
        bulk: 1.0,
        width: 40.0,
        scale: 1.0,
        sizes: None,
        height: 100.0,
        hip_height: 40.0,
        ankle_height: 0.0,
        centre_height: 50.0,
        head_joint: None,
        trunk_joint: None,
        middle_joint: None,
        foot_radius: 5.0,
        foot_height: 0.0,
        step_height: 40.0,
        weight: 100.0,
        maximum_slope: 50.0,
        edge_slope: 30.0,
        support: None,
        carries: CarryRule::Large,
    };

    /// A floor whose height and slope change where X becomes positive.
    fn arena(height: f32, slope: f32) -> Arena {
        let half = |from: f32, to: f32, start: f32, end: f32| {
            let corner = |x: f32, z: f32| Vec3::new(x, if x == from { start } else { end }, z);
            let corners = [
                corner(from, -SIZE),
                corner(from, SIZE),
                corner(to, SIZE),
                corner(to, -SIZE),
            ];
            let normal = (corners[1] - corners[0])
                .cross(corners[2] - corners[0])
                .normalize();
            [[0, 1, 2], [0, 2, 3]].map(|indices| CollisionTriangle {
                corners: indices.map(|index| corners[index]),
                normal,
            })
        };
        let mut triangles = half(-SIZE, 0.0, 0.0, 0.0).to_vec();
        triangles.extend(half(0.0, SIZE, height, height + slope * SIZE));
        Arena::new(ArenaSurfaces {
            floor: CollisionMesh {
                origin: glam::Vec2::splat(-SIZE),
                cell_size: SIZE * 2.0,
                rows: 1,
                columns: 1,
                cells: vec![(0..triangles.len()).collect()],
                triangles,
            },
            walls: CollisionMesh::default(),
            ceiling: CollisionMesh::default(),
            bounds: StageBounds {
                minimum: [-SIZE, -SIZE, -SIZE],
                maximum: [SIZE, 500.0, SIZE],
            },
            margins: ArenaMargins {
                units: 20.0,
                shots: 0.0,
                lowest_shot: -SIZE,
                hanging_wall: -0.5,
            },
        })
    }

    fn walk(arena: &Arena, unit: &mut UnitState, ticks: usize) {
        unit.flies = false;
        advance(arena, unit, ticks);
    }

    fn fly(arena: &Arena, unit: &mut UnitState, ticks: usize) {
        unit.flies = true;
        advance(arena, unit, ticks);
    }

    fn advance(arena: &Arena, unit: &mut UnitState, ticks: usize) {
        advance_within(None, arena, unit, ticks);
    }

    fn advance_within(limits: Option<SpeedLimits>, arena: &Arena, unit: &mut UnitState, ticks: usize) {
        let body = BodyMotion {
            limits,
            ..motion(arena, unit.feet_lift)
        };
        (0..ticks).for_each(|_| body.advance(unit));
    }

    /// How a unit moves whose feet are at some height over its place.
    fn motion(arena: &Arena, feet_lift: f32) -> BodyMotion<'_> {
        BodyMotion {
            arena,
            body: &BODY,
            unit: UnitId(0),
            carriers: &[],
            terminal_speed: -30.0,
            limits: None,
            steering: Heading::default(),
            feet_lift,
            steep_slope_slowdown: 0.9,
        }
    }

    /// A unit that goes towards positive X.
    fn walker() -> UnitState {
        UnitState {
            position: Vec3::new(-50.0, 0.0, 0.0),
            heading: Heading::from_degrees(90.0),
            speed: 10.0,
            slope_limit: BODY.maximum_slope,
            tempo: 1.0,
            stride: 1.0,
            size: 1.0,
            grounded: true,
            ..UnitState::default()
        }
    }

    #[test]
    fn a_unit_walks_over_a_small_step_but_not_a_big_one() {
        let mut unit = walker();
        walk(&arena(30.0, 0.0), &mut unit, 10);
        assert!(
            (unit.position - Vec3::new(50.0, 30.0, 0.0)).length() < 1e-3,
            "{}",
            unit.position
        );

        let mut unit = walker();
        walk(&arena(60.0, 0.0), &mut unit, 10);
        assert!(
            unit.position.x <= 0.0 && unit.position.y == 0.0,
            "{}",
            unit.position
        );
    }

    #[test]
    fn a_unit_that_keeps_to_the_ground_stays_where_it_is_until_it_no_longer_rises() {
        let mut unit = UnitState {
            position: Vec3::new(-500.0, 0.0, 0.0),
            vertical_speed: 20.0,
            gravity: -5.0,
            keeps_ground: true,
            ..walker()
        };
        walk(&arena(0.0, 0.0), &mut unit, 4);
        assert_eq!((unit.position.x, unit.position.y), (-500.0, 0.0));
        assert_eq!((unit.vertical_speed, unit.grounded), (0.0, true));
        walk(&arena(0.0, 0.0), &mut unit, 2);
        assert_eq!((unit.position.x, unit.position.y), (-480.0, 0.0));
    }

    #[test]
    fn a_unit_that_hardly_rises_does_not_leave_the_ground() {
        for (vertical_speed, grounded) in [(1.0, false), (1e-5, true)] {
            let mut unit = UnitState {
                vertical_speed,
                ..walker()
            };
            walk(&arena(0.0, 0.0), &mut unit, 1);
            assert_eq!(unit.grounded, grounded, "{vertical_speed}");
        }
    }

    #[test]
    fn a_unit_that_keeps_to_the_ground_does_not_leave_an_edge() {
        let mut unit = UnitState {
            keeps_ground: true,
            ..walker()
        };
        walk(&arena(-100.0, 0.0), &mut unit, 10);
        assert!(unit.position.x <= 0.0 && unit.grounded, "{}", unit.position);
        unit.keeps_ground = false;
        walk(&arena(-100.0, 0.0), &mut unit, 2);
        assert!(unit.position.x > 0.0 && !unit.grounded, "{}", unit.position);
    }

    #[test]
    fn a_unit_goes_as_fast_along_a_slope_as_on_a_flat_floor() {
        // A slope of 3 for 4, which is 5 long.
        let mut unit = UnitState {
            position: Vec3::new(100.0, 75.0, 0.0),
            ..walker()
        };
        walk(&arena(0.0, 0.75), &mut unit, 5);
        assert!(
            (unit.position - Vec3::new(140.0, 105.0, 0.0)).length() < 1e-3,
            "{}",
            unit.position
        );
    }

    #[test]
    fn the_edge_of_the_stage_stops_a_unit_and_sends_it_back() {
        let arena = arena(0.0, 0.0);
        let mut unit = UnitState {
            position: Vec3::new(SIZE - 35.0, 0.0, 0.0),
            heading: Heading::from_degrees(60.0),
            ..walker()
        };
        walk(&arena, &mut unit, 1);
        assert_eq!(unit.rebound, None);
        walk(&arena, &mut unit, 1);
        assert_eq!(unit.position.x, SIZE - 20.0);
        let rebound = unit.rebound.expect("an edge").degrees();
        assert!((rebound + 60.0).abs() < 1e-3, "{rebound}");
    }

    #[test]
    fn a_clip_moves_the_unit_along_its_heading_only_when_it_is_made_to() {
        let arena = arena(0.0, 0.0);
        let mut unit = UnitState {
            speed: 0.0,
            ..walker()
        };
        unit.body.movement = Vec3::new(2.0, 0.0, 5.0);
        walk(&arena, &mut unit, 1);
        assert_eq!(unit.position, Vec3::X * -50.0);
        unit.body.movement = Vec3::new(2.0, 0.0, 5.0);
        unit.body.animation.moves_unit = true;
        walk(&arena, &mut unit, 1);
        let expected = Vec3::new(-45.0, 0.0, -2.0);
        assert!((unit.position - expected).length() < 1e-3, "{}", unit.position);
    }

    #[test]
    fn a_unit_that_goes_back_can_still_have_its_clip_take_it_ahead() {
        let arena = arena(0.0, 0.0);
        let mut unit = UnitState {
            speed: 0.0,
            facing: Heading::from_degrees(270.0),
            ..walker()
        };
        unit.body.movement = Vec3::new(0.0, 0.0, 5.0);
        unit.body.animation.moves_unit = true;
        walk(&arena, &mut unit, 1);
        assert!(
            (unit.position - Vec3::X * -45.0).length() < 1e-3,
            "{}",
            unit.position
        );
        unit.body.movement = Vec3::new(0.0, 0.0, 5.0);
        unit.clip_goes_ahead = true;
        walk(&arena, &mut unit, 1);
        assert!(
            (unit.position - Vec3::X * -50.0).length() < 1e-3,
            "{}",
            unit.position
        );
    }

    #[test]
    fn a_clip_takes_its_unit_the_way_from_before_the_turn_unless_it_comes_after_it() {
        for (comes_last, expected) in [(false, Vec3::X * -45.0), (true, Vec3::new(-50.0, 0.0, 5.0))] {
            let mut unit = UnitState {
                speed: 0.0,
                ..walker()
            };
            unit.body.movement = Vec3::new(0.0, 0.0, 5.0);
            unit.body.animation.moves_unit = true;
            if !comes_last {
                unit.follow_clip();
            }
            unit.heading = Heading::default();
            walk(&arena(0.0, 0.0), &mut unit, 1);
            assert!((unit.position - expected).length() < 1e-3, "{}", unit.position);
        }
    }

    #[test]
    fn only_its_clip_moves_a_unit_that_stays_put() {
        let arena = arena(0.0, 0.0);
        let mut unit = UnitState {
            speed: 10.0,
            acceleration: -1.0,
            stays_put: true,
            ..walker()
        };
        unit.body.movement = Vec3::new(0.0, 0.0, 5.0);
        unit.body.animation.moves_unit = true;
        walk(&arena, &mut unit, 1);
        assert!(
            (unit.position - Vec3::X * -45.0).length() < 1e-3,
            "{}",
            unit.position
        );
        assert_eq!((unit.speed, unit.acceleration), (10.0, -1.0));
        unit.stays_put = false;
        walk(&arena, &mut unit, 1);
        assert!(
            (unit.position - Vec3::X * -35.0).length() < 1e-3,
            "{}",
            unit.position
        );
        assert_eq!(unit.speed, 9.0);
    }

    #[test]
    fn a_unit_glides_with_what_is_left_of_its_momentum() {
        let mut unit = UnitState {
            speed: 0.0,
            momentum: Vec3::X * 8.0,
            glide: 0.5,
            ..walker()
        };
        walk(&arena(0.0, 0.0), &mut unit, 2);
        assert_eq!((unit.position.x, unit.last_movement.x), (-44.0, 2.0));
    }

    #[test]
    fn a_unit_leaves_the_ground_at_an_edge() {
        let mut unit = walker();
        walk(&arena(-200.0, 0.0), &mut unit, 6);
        assert!(!unit.grounded);
        assert_eq!((unit.position.y, unit.air_ticks), (0.0, 1));
    }

    #[test]
    fn a_unit_falls_until_it_lands() {
        let mut unit = UnitState {
            position: Vec3::new(-50.0, 100.0, 0.0),
            gravity: -1.0,
            slope_limit: BODY.maximum_slope,
            tempo: 1.0,
            stride: 1.0,
            size: 1.0,
            ..UnitState::default()
        };
        let arena = arena(0.0, 0.0);
        fly(&arena, &mut unit, 5);
        // The speed changes after the movement: 0 + 1 + 2 + 3 + 4.
        assert_eq!(
            (unit.position.y, unit.floor_gap, unit.grounded),
            (90.0, 90.0, false)
        );
        fly(&arena, &mut unit, 20);
        assert_eq!((unit.position.y, unit.floor_gap, unit.grounded), (0.0, 0.0, true));
    }

    /// A unit that falls from a height over a flat floor, its feet being higher than its place.
    fn lifted(height: f32, feet_lift: f32) -> UnitState {
        UnitState {
            position: Vec3::new(-50.0, height, 0.0),
            feet_lift,
            gravity: -1.0,
            ..walker()
        }
    }

    #[test]
    fn a_unit_lands_once_its_feet_are_on_the_floor() {
        let arena = arena(0.0, 0.0);
        let mut unit = lifted(0.0, 30.0);
        fly(&arena, &mut unit, 5);
        assert_eq!(
            (unit.position.y, unit.floor_gap, unit.grounded),
            (-10.0, 20.0, false)
        );
        fly(&arena, &mut unit, 5);
        assert_eq!(
            (unit.position.y, unit.floor_gap, unit.grounded),
            (-30.0, 0.0, true)
        );
        unit.settle();
        assert_eq!((unit.position.y, unit.feet_lift), (-30.0, 30.0));
        unit.flies = false;
        unit.settle();
        assert_eq!((unit.position.y, unit.feet_lift), (0.0, 0.0));
    }

    #[test]
    fn a_unit_whose_feet_were_too_high_over_its_place_does_not_stay_on_another() {
        let ride = Ride {
            carrier: CarrierId::Unit(UnitId(1)),
            platform: 0,
        };
        for (feet_lift, height, is_held) in [(90.0, 100.0, true), (110.0, 10.0, false)] {
            let mut unit = UnitState {
                ride: Some(ride),
                feet_lift,
                position: Vec3::Y * 10.0,
                ..walker()
            };
            unit.settle();
            assert_eq!((unit.position.y, unit.feet_lift), (height, 0.0));
            assert_eq!(unit.ride.is_some(), is_held);
        }
    }

    #[test]
    fn a_unit_lands_when_its_new_pose_puts_its_feet_under_the_floor() {
        let arena = arena(0.0, 0.0);
        let mut unit = UnitState {
            flies: true,
            grounded: false,
            last_movement: Vec3::new(20.0, -5.0, 0.0),
            ..lifted(-10.0, 15.0)
        };
        motion(&arena, 15.0).land_in_pose(&mut unit);
        assert_eq!((unit.position.y, unit.grounded), (-10.0, false));
        let sinking = unit.clone();
        motion(&arena, 4.0).land_in_pose(&mut unit);
        assert_eq!((unit.position.y, unit.grounded), (-4.0, true));
        // It does not land while it goes up.
        let mut rising = UnitState {
            last_movement: Vec3::Y,
            ..sinking
        };
        motion(&arena, 4.0).land_in_pose(&mut rising);
        assert_eq!((rising.position.y, rising.grounded), (-10.0, false));
    }

    /// The top of something 100 high in the middle of the stage.
    fn platform() -> StandingPlatform {
        let volume = Volume {
            joint: None,
            centre: [0.0, 50.0, 0.0],
            shape: Shape::Cylinder {
                half_height: 50.0,
                radius: 30.0,
            },
        };
        StandingPlatform::new(&volume, &glam::Affine3A::IDENTITY, 1.0)
    }

    /// Where a unit that falls from a height over that thing is after some ticks, and whether it stands on it.
    ///
    /// That thing is another unit when it has a body, or else an obstacle.
    fn over_platform(body: &BodyDefinition, is_unit: bool, height: f32, ticks: usize) -> (f32, bool) {
        let mut arena = arena(0.0, 0.0);
        let carriers = if is_unit {
            let platforms = std::iter::once([platform(), platform()]);
            Vec::from_iter(Carrier::new(CarrierId::Unit(UnitId(1)), platforms))
        } else {
            arena.set_standing(vec![StandingSolid {
                platforms: vec![platform()],
                ..StandingSolid::default()
            }]);
            Vec::new()
        };
        let motion = BodyMotion {
            arena: &arena,
            body,
            unit: UnitId(0),
            carriers: &carriers,
            terminal_speed: -30.0,
            limits: None,
            steering: Heading::default(),
            feet_lift: 0.0,
            steep_slope_slowdown: 0.9,
        };
        let mut unit = UnitState {
            position: Vec3::Y * height,
            speed: 0.0,
            gravity: -1.0,
            flies: true,
            ..walker()
        };
        (0..ticks).for_each(|_| motion.advance(&mut unit));
        (unit.position.y, unit.grounded && unit.ride.is_some())
    }

    #[test]
    fn a_unit_stands_right_on_what_carries_it() {
        for is_unit in [false, true] {
            assert_eq!(over_platform(&BODY, is_unit, 150.0, 20), (100.0, true));
        }
    }

    #[test]
    fn a_unit_whose_foot_sphere_is_under_its_place_stands_that_much_higher() {
        let body = BodyDefinition {
            foot_height: -60.0,
            ..BODY
        };
        for is_unit in [false, true] {
            assert_eq!(over_platform(&body, is_unit, 210.0, 20), (160.0, true));
        }
    }

    #[test]
    fn what_carries_a_unit_takes_hold_of_its_feet_a_little_before_the_floor_does() {
        assert_eq!(over_platform(&BODY, false, 104.0, 1), (100.0, true));
        assert_eq!(over_platform(&BODY, false, 106.0, 1), (106.0, false));
        let mut unit = lifted(4.0, 0.0);
        fly(&arena(0.0, 0.0), &mut unit, 1);
        assert_eq!((unit.position.y, unit.grounded), (4.0, false));
    }

    #[test]
    fn a_unit_in_the_air_can_be_lower_than_the_floor_its_feet_are_over() {
        let arena = arena(0.0, 0.0);
        let mut unit = lifted(-20.0, 30.0);
        fly(&arena, &mut unit, 1);
        assert!(!unit.grounded);
        unit.settle();
        assert_eq!(unit.position.y, -20.0);
    }

    #[test]
    fn a_unit_slides_down_a_steep_slope() {
        let mut unit = UnitState {
            position: Vec3::new(100.0, 250.0, 0.0),
            gravity: -1.0,
            slope_limit: BODY.maximum_slope,
            tempo: 1.0,
            stride: 1.0,
            size: 1.0,
            ..UnitState::default()
        };
        let arena = arena(0.0, 2.0);
        fly(&arena, &mut unit, 30);
        assert!(unit.position.x < 100.0 && !unit.grounded, "{}", unit.position);
        fly(&arena, &mut unit, 60);
        assert!(unit.position.x <= 0.0 && unit.grounded, "{}", unit.position);
    }

    #[test]
    fn the_limits_of_a_borg_hold_what_it_gives_itself() {
        let limits = SpeedLimits {
            speed: 8.0,
            rise: 12.0,
        };
        let arena = arena(0.0, 0.0);
        let speeds = |acceleration| {
            let mut unit = UnitState {
                acceleration,
                vertical_speed: 20.0,
                flies: true,
                ..walker()
            };
            advance_within(Some(limits), &arena, &mut unit, 1);
            (unit.speed, unit.vertical_speed)
        };
        assert_eq!(speeds(1.0), (8.0, 12.0));
        // A unit that does not push itself keeps the speed something else gave it.
        assert_eq!(speeds(0.0), (10.0, 12.0));
    }

    #[test]
    fn a_unit_stays_in_the_stage() {
        let mut unit = UnitState {
            speed: 300.0,
            heading: Heading::from_degrees(-90.0),
            ..walker()
        };
        let arena = arena(0.0, 0.0);
        walk(&arena, &mut unit, 10);
        assert_eq!(unit.position.x, -980.0);
        unit.vertical_speed = 300.0;
        fly(&arena, &mut unit, 5);
        assert_eq!((unit.position.y, unit.vertical_speed), (500.0 - BODY.height, 0.0));
    }
}
