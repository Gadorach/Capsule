use capsule_content::definition::CameraDefinition;
use capsule_content::definition::borg::BorgCamera;
use capsule_render::scene::{Lens, LensShape};
use capsule_simulation::angle::Heading;
use glam::{Vec2, Vec3};

use super::sight::Sight;

/// Horizontal distance under which a direction means nothing.
const SHORTEST_DISTANCE: f32 = 0.001;
/// How far ahead the camera looks for its target, in distances to the unit.
const SIGHT_REACH: f32 = 2.0;

/// A camera that stays behind a unit, in front of its target.
#[derive(Debug, Clone, PartialEq)]
pub struct FollowCamera {
    definition: CameraDefinition,
    borg: BorgCamera,
    /// Place that slowly goes behind the unit, on the way from the focus to the eye.
    trail: Vec3,
    /// Horizontal distance from the trail to the focus.
    distance: f32,
    /// Horizontal direction from the trail to the focus.
    heading: Heading,
    /// Height of the focus above the feet of the unit once it rests.
    height: f32,
    focus: Vec3,
    eye: Vec3,
    aim: CameraAim,
    /// Ticks the camera is still held back for.
    held_ticks: u32,
    /// Whether the camera can be too far from the unit, which it only comes near to little by little.
    is_away: bool,
}

/// What a camera does with the target of its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CameraAim {
    /// The unit has none.
    Nothing,
    /// The camera quickly turns to a new one.
    Turning(usize),
    /// The camera keeps it in front of the unit.
    Facing(usize),
}

/// What a camera follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowedUnit {
    /// Where the feet of the unit are.
    pub position: Vec3,
    /// Direction the unit looks at.
    pub facing: Heading,
    /// Height above the feet of the unit the camera first looks at.
    pub focus_height: f32,
    /// Distance to the unit the camera comes from.
    pub distance: f32,
}

/// What a camera has to follow during a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraOrder {
    /// Where the camera stays around the borg the unit is.
    pub borg: BorgCamera,
    /// Where the feet of the unit are.
    pub position: Vec3,
    /// Height of the unit.
    pub height: f32,
    /// What the unit aims at.
    pub target: Option<AimedPoint>,
    /// Whether the unit suddenly goes away, or another one carries it.
    pub is_swift: bool,
    /// Ticks the camera will still be held back for if this is the last tick in which something sends the unit away.
    pub held_after: Option<u32>,
}

/// What a unit aims at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimedPoint {
    /// Position of the unit it aims at among the others.
    pub unit: usize,
    /// Place of the body it aims at.
    pub point: Vec3,
}

impl FollowCamera {
    /// Puts the camera far behind a unit, from where it comes.
    pub fn new(definition: CameraDefinition, borg: BorgCamera, unit: FollowedUnit) -> Self {
        let mut camera = Self {
            trail: Vec3::ZERO,
            distance: unit.distance,
            heading: unit.facing,
            height: unit.focus_height,
            focus: unit.position + Vec3::Y * unit.focus_height,
            eye: Vec3::ZERO,
            aim: CameraAim::Nothing,
            held_ticks: 0,
            is_away: false,
            definition,
            borg,
        };
        camera.trail = camera.place_behind(camera.definition.pitch);
        camera.place_eye();
        camera.trail = camera.place_behind(0.0);
        camera
    }

    /// Follows the unit for one tick.
    pub fn advance(&mut self, order: &CameraOrder) {
        self.held_ticks = order
            .held_after
            .unwrap_or_else(|| self.held_ticks.saturating_sub(1));
        self.choose_aim(order);
        let sight = Sight::new(self.eye, self.focus);
        self.follow_unit(order);
        let to_face =
            |target: AimedPoint| sight.point_to_face(target.point, &self.borg, self.distance * SIGHT_REACH);
        let point = order.target.map(to_face);
        match (self.aim, point) {
            (CameraAim::Turning(unit), Some(point)) => {
                if self.turn_to(point) {
                    self.aim = CameraAim::Facing(unit);
                }
            }
            (CameraAim::Facing(_), Some(point)) => self.face(point, order.is_swift),
            // The camera waits where it is.
            (CameraAim::Nothing, _) if self.held_ticks > 0 => {}
            _ => self.settle(),
        }
        self.distance = self.look_from_trail();
        let limit = self.steepest_pitch(order);
        let pitch = self.trail_pitch();
        if pitch.abs() > limit {
            self.pull_trail(limit.copysign(pitch));
        }
        if self.is_away {
            return;
        }
        let nearest = self.borg.minimum_distance;
        let allowed = self.distance.max(nearest).min(self.borg.maximum_distance);
        if allowed != self.distance {
            self.distance = allowed;
            self.pull_trail(pitch.max(-limit).min(limit));
        }
    }

    /// Whether the camera is still on its way to a new target.
    pub const fn is_turning(&self) -> bool {
        matches!(self.aim, CameraAim::Turning(_))
    }

    /// Place of the camera.
    pub const fn eye(&self) -> Vec3 {
        self.eye
    }

    /// Place the camera looks at.
    pub const fn focus(&self) -> Vec3 {
        self.focus
    }

    /// Direction the player looks at.
    pub const fn heading(&self) -> Heading {
        self.heading
    }

    /// The optics.
    pub const fn lens(&self) -> Lens {
        Lens {
            shape: LensShape::Perspective {
                field_of_view: self.definition.field_of_view,
            },
            near: self.definition.near,
            far: self.definition.far,
        }
    }

    /// Turns to a new target, or to one that goes behind the unit.
    fn choose_aim(&mut self, order: &CameraOrder) {
        self.aim = match (self.aim, order.target) {
            _ if self.held_ticks > 0 => CameraAim::Nothing,
            (_, None) => CameraAim::Nothing,
            (CameraAim::Facing(unit), Some(target)) if unit == target.unit && self.is_past_focus(target) => {
                CameraAim::Facing(unit)
            }
            (_, Some(target)) => CameraAim::Turning(target.unit),
        };
    }

    /// Whether the target is farther than the unit, in the direction of the camera.
    fn is_past_focus(&self, target: AimedPoint) -> bool {
        (target.point - self.focus).dot(self.heading.vector()) >= 0.0
    }

    /// Looks at where the unit is now.
    fn follow_unit(&mut self, order: &CameraOrder) {
        self.borg = order.borg;
        let share = self.definition.focus_follow;
        self.height += (self.borg.height - self.height) * share;
        let height = order.position.y + self.height;
        let height = self.focus.y + (height - self.focus.y) * share;
        let is_held = self.held_ticks > 0;
        let place = if is_held {
            self.focus.lerp(order.position, self.definition.held.follow)
        } else {
            order.position
        };
        self.focus = place.with_y(height);
        let (nearest, farthest) = (self.borg.minimum_distance, self.borg.maximum_distance);
        let distance = horizontal(self.trail - self.focus).length();
        self.is_away = is_held || self.is_away && distance > farthest;
        self.distance = if self.is_away {
            distance + (farthest - distance) * self.definition.held.return_follow
        } else {
            distance.min(farthest).max(nearest)
        };
    }

    /// Goes behind the unit, where it comes from.
    fn settle(&mut self) {
        self.look_from_trail();
        let place = self.place_behind(self.definition.pitch);
        let sideways = self.trail.lerp(place, self.definition.horizontal_follow);
        let upwards = self.trail.lerp(place, self.definition.vertical_follow);
        self.trail = sideways.with_y(upwards.y);
        self.place_eye();
    }

    /// Turns around the unit to a point, and tells whether it is now ahead.
    fn turn_to(&mut self, point: Vec3) -> bool {
        let limit = self.definition.target.turn_limit;
        let heading = Heading::of(horizontal(self.focus - self.eye));
        let turn = heading.turn_to(Heading::of(horizontal(point - self.focus)));
        let heading = heading.turned(turn.max(-limit).min(limit));
        let place = self.focus - heading.vector() * self.distance;
        self.trail = self.trail.lerp(place, self.definition.target.turn_follow);
        self.place_eye();
        self.trail = self.eye;
        turn.abs() <= limit
    }

    /// Goes where a point is behind the unit.
    fn face(&mut self, point: Vec3, is_swift: bool) {
        let place = self.focus + (self.focus - point).normalize_or_zero() * self.distance;
        let share = if is_swift {
            self.definition.swift.follow
        } else {
            self.definition.target.follow(self.distance)
        };
        self.trail = self.trail.lerp(place, share);
        self.place_eye();
    }

    /// Steepest angle above or under the horizon, which a target near the unit lowers.
    fn steepest_pitch(&self, order: &CameraOrder) -> f32 {
        let (near, far) = (self.definition.near_pitch, self.definition.maximum_pitch);
        order.target.map_or(far, |target| {
            let heights = target.point.distance(self.focus) / order.height;
            (self.definition.pitch_gain * heights).min(far).max(near)
        })
    }

    /// Updates the direction from the trail to the focus, and gives their horizontal distance.
    fn look_from_trail(&mut self) -> f32 {
        let way = horizontal(self.focus - self.trail);
        let distance = way.length();
        if distance > SHORTEST_DISTANCE {
            self.heading = Heading::of(way);
        }
        distance
    }

    /// Angle of the trail above the focus, in degrees.
    fn trail_pitch(&self) -> f32 {
        (self.trail.y - self.focus.y).atan2(self.distance).to_degrees()
    }

    /// The place behind the focus at an angle above it.
    fn place_behind(&self, pitch: f32) -> Vec3 {
        let height = self.distance * pitch.to_radians().tan();
        self.focus - self.heading.vector() * self.distance + Vec3::Y * height
    }

    fn pull_trail(&mut self, pitch: f32) {
        let place = self.place_behind(pitch);
        self.trail = self.trail.lerp(place, self.definition.distance_follow);
        self.place_eye();
    }

    fn place_eye(&mut self) {
        self.eye = self.focus + (self.trail - self.focus).normalize_or_zero() * self.distance;
    }
}

const fn horizontal(way: Vec3) -> Vec2 {
    Vec2::new(way.x, way.z)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use capsule_content::definition::borg::EndView;
    use capsule_content::definition::{
        CameraPath, DistanceFollow, EndDefinition, HeldView, RovingDefinition, ShotRules, SwiftFollow,
        TargetView, VeilDefinition,
    };

    use super::*;

    const BORG: BorgCamera = BorgCamera {
        height: 50.0,
        minimum_distance: 200.0,
        maximum_distance: 300.0,
        lowest_target: 5.7,
        highest_target: 12.7,
        end: EndView {
            height: 0.0,
            start_distance: 0.0,
            end_distance: 0.0,
            sides: [0.0; 2],
        },
    };
    /// What the camera follows while nothing moves.
    const STILL: CameraOrder = CameraOrder {
        borg: BORG,
        position: Vec3::ZERO,
        height: 60.0,
        target: None,
        is_swift: false,
        held_after: None,
    };

    fn definition() -> CameraDefinition {
        CameraDefinition {
            veil: VeilDefinition::default(),
            field_of_view: 45.0,
            near: 10.0,
            far: 1000.0,
            pitch: 8.4375,
            maximum_pitch: 67.5,
            near_pitch: 20.0,
            pitch_gain: 30.0,
            start_distance: 4.0,
            size_share: 0.5,
            focus_follow: 0.5,
            horizontal_follow: 0.2,
            vertical_follow: 0.1,
            distance_follow: 0.25,
            target: TargetView {
                turn_limit: 33.75,
                turn_follow: 0.3333,
                near: DistanceFollow {
                    distance: 1000.0,
                    follow: 0.25,
                },
                far: DistanceFollow {
                    distance: 3000.0,
                    follow: 0.04,
                },
            },
            held: HeldView {
                follow: 0.1,
                conditions: BTreeMap::new(),
                roles: BTreeMap::new(),
                return_follow: 0.2,
            },
            swift: SwiftFollow {
                follow: 0.3333,
                roles: Vec::new(),
            },
            watch: CameraPath::default(),
            roving: RovingDefinition::default(),
            openings: BTreeMap::new(),
            end: EndDefinition::default(),
            shots: ShotRules::default(),
            layouts: Vec::new(),
        }
    }

    fn camera() -> FollowCamera {
        let unit = FollowedUnit {
            position: Vec3::ZERO,
            facing: Heading::default(),
            focus_height: 50.0,
            distance: 1200.0,
        };
        FollowCamera::new(definition(), BORG, unit)
    }

    /// A camera that has followed something that stays where it is.
    fn settled(order: &CameraOrder) -> FollowCamera {
        let mut camera = camera();
        for _ in 0..120 {
            camera.advance(order);
        }
        camera
    }

    fn aiming_at(unit: usize, point: Vec3) -> CameraOrder {
        CameraOrder {
            target: Some(AimedPoint { unit, point }),
            ..STILL
        }
    }

    #[test]
    fn a_new_camera_comes_from_far_behind_the_unit() {
        let far = camera();
        assert!(far.eye().z < -1000.0 && far.eye().y > 50.0, "{far:?}");
        let near = settled(&STILL);
        assert_eq!(
            (far.heading(), near.heading()),
            (Heading::default(), Heading::default())
        );
        let distance = near.eye().distance(near.focus());
        assert!(
            (200.0..=301.0).contains(&distance) && near.eye().y > 50.0,
            "{near:?}"
        );
    }

    #[test]
    fn the_camera_stays_in_reach_of_a_running_unit() {
        let mut camera = camera();
        let mut position = Vec3::ZERO;
        for _ in 0..600 {
            position.x += 12.0;
            let order = CameraOrder { position, ..STILL };
            camera.advance(&order);
        }
        let distance = camera.eye().distance(camera.focus());
        assert!((200.0..=301.0).contains(&distance), "{distance}");
        assert!((camera.heading().degrees() - 90.0).abs() < 5.0, "{camera:?}");
    }

    #[test]
    fn the_camera_quickly_turns_to_a_new_target_then_keeps_it_ahead() {
        let mut camera = settled(&STILL);
        let mut order = aiming_at(1, Vec3::new(500.0, 50.0, 0.0));
        let ticks = (1..60).find(|_| {
            camera.advance(&order);
            !camera.is_turning()
        });
        assert!(ticks.is_some_and(|ticks| ticks < 10), "{ticks:?}");
        for _ in 0..60 {
            camera.advance(&order);
        }
        assert!((camera.heading().degrees() - 90.0).abs() < 2.0, "{camera:?}");
        for tick in 0..90 {
            let around = Heading::from_degrees(90.0 + tick as f32).vector();
            order.target = aiming_at(1, around * 500.0 + Vec3::Y * 50.0).target;
            camera.advance(&order);
            assert!(!camera.is_turning());
        }
        assert!((camera.heading().degrees() - 180.0).abs() < 10.0, "{camera:?}");
        camera.advance(&aiming_at(2, Vec3::new(0.0, 50.0, 500.0)));
        assert!(camera.is_turning());
    }

    #[test]
    fn the_camera_keeps_up_with_a_unit_that_suddenly_goes_away() {
        let far = Vec3::new(0.0, 50.0, 5000.0);
        let order = aiming_at(1, far);
        let usual = settled(&order);
        let turn = |is_swift| {
            let mut camera = usual.clone();
            let order = CameraOrder {
                is_swift,
                ..aiming_at(1, far + Vec3::X * 1000.0)
            };
            camera.advance(&order);
            camera.heading().degrees()
        };
        assert!(turn(true) > turn(false) * 1.2, "{} {}", turn(true), turn(false));
    }

    #[test]
    fn the_camera_slowly_goes_to_a_unit_that_something_sends_away() {
        let mut camera = settled(&STILL);
        let away = CameraOrder {
            position: Vec3::X * 1000.0,
            held_after: Some(2),
            ..STILL
        };
        camera.advance(&away);
        assert!((camera.focus().x - 100.0).abs() < 1e-3, "{camera:?}");
        let after = CameraOrder {
            held_after: None,
            ..away
        };
        camera.advance(&after);
        assert!((camera.focus().x - 190.0).abs() < 1e-3, "{camera:?}");
        camera.advance(&after);
        assert_eq!(camera.focus().x, 1000.0);
    }

    #[test]
    fn a_camera_that_was_held_comes_near_little_by_little() {
        let mut camera = settled(&STILL);
        let eye = camera.eye();
        let away = CameraOrder {
            position: Vec3::Z * 1000.0,
            held_after: Some(2),
            ..STILL
        };
        let after = CameraOrder {
            held_after: None,
            ..away
        };
        for order in [&away, &away, &after] {
            camera.advance(order);
            assert_eq!(camera.eye(), eye);
        }
        let mut distances = (0..240).map(|_| {
            camera.advance(&after);
            camera.eye().distance(camera.focus())
        });
        let first = distances.next().expect("a tick");
        assert!((1_000.0..1_200.0).contains(&first), "{first}");
        let last = distances.last().expect("a tick");
        assert!((200.0..=301.0).contains(&last), "{last}");
    }

    #[test]
    fn a_target_that_goes_behind_the_unit_makes_the_camera_turn() {
        let ahead = aiming_at(1, Vec3::new(0.0, 50.0, 500.0));
        let mut camera = settled(&ahead);
        assert!(!camera.is_turning());
        let behind = aiming_at(1, Vec3::new(20.0, 50.0, -500.0));
        camera.advance(&behind);
        assert!(camera.is_turning());
        for _ in 0..60 {
            camera.advance(&behind);
        }
        assert!(
            camera.heading().turn_to(Heading::from_degrees(180.0)).abs() < 5.0,
            "{camera:?}"
        );
    }

    #[test]
    fn a_target_in_the_air_is_not_higher_in_the_view_than_the_borg_lets_it() {
        let target = Vec3::new(0.0, 400.0, 800.0);
        let camera = settled(&aiming_at(1, target));
        let pitch = |way: Vec3| way.y.atan2(way.z).to_degrees();
        let rise = pitch(target - camera.eye()) - pitch(camera.focus() - camera.eye());
        assert!((4.0..14.0).contains(&rise), "{rise} {camera:?}");
    }

    #[test]
    fn the_camera_goes_under_the_floor_to_show_a_target_high_in_the_air() {
        let camera = settled(&aiming_at(1, Vec3::new(0.0, 1500.0, 500.0)));
        assert!(camera.eye().y < STILL.position.y, "{camera:?}");
    }
}
