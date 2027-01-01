use capsule_content::definition::{DrawnTurn, RovingDefinition, RovingShot, ShotDistance};
use fastrand::Rng;
use glam::{Quat, Vec3};

use super::{RovingScene, RovingSubject, RovingWay};
use crate::angle::Heading;
use crate::luck::Draw;

/// Camera endpoints for one simulation tick, before renderer interpolation.
#[derive(Debug, Clone, PartialEq)]
pub struct RovingLook {
    /// Position of the camera.
    pub eye: Vec3,
    /// Point the camera is looking at.
    pub focus: Vec3,
}

/// Horizontal distance under which a direction means nothing.
const SHORTEST_DISTANCE: f32 = 0.001;
/// Turn to what is behind, in degrees.
const HALF_TURN: f32 = 180.0;

/// A camera that goes from a unit to the one it aims at, and shows each of them its own way.
#[derive(Debug, Clone, PartialEq)]
pub struct RovingCamera {
    definition: RovingDefinition,
    /// Position of the unit it shows.
    unit: usize,
    /// Ticks before it goes to another one.
    ticks: u32,
    /// What it does, or nothing when it has just come to its unit.
    way: Option<RovingWay>,
    /// Whether something hides the unit, or the unit has left.
    is_lost: bool,
    /// Height over the feet of the unit it looks at.
    height: f32,
    focus: Vec3,
    /// The last picture that shows the unit.
    look: Option<RovingLook>,
}

impl RovingCamera {
    /// A camera that has not found any unit yet.
    pub const fn new(definition: RovingDefinition) -> Self {
        Self {
            definition,
            unit: 0,
            ticks: 0,
            way: None,
            is_lost: false,
            height: 0.0,
            focus: Vec3::ZERO,
            look: None,
        }
    }

    /// Where the camera is, or nothing before it has seen a unit.
    pub fn look(&self) -> Option<RovingLook> {
        self.look.clone()
    }

    /// Index in the roving scene for the current shot. While a new shot
    /// is obstructed, the camera holds its previous focus instead.
    #[must_use]
    pub fn subject(&self) -> Option<usize> {
        (self.way.is_some() && !self.is_lost).then_some(self.unit)
    }

    /// Moves for one tick.
    /// Two ticks go by between a picture that is hidden and the next one.
    pub fn advance(&mut self, scene: &RovingScene, chance: &mut Rng) {
        self.ticks = self.ticks.saturating_sub(1);
        if self.ticks == 0 {
            self.choose_unit(&scene.subjects);
            self.ticks = self.definition.ticks;
            self.way = None;
            self.is_lost = false;
        }
        let subject = scene.subjects.get(self.unit).filter(|subject| subject.is_there);
        let Some(subject) = subject.filter(|_| !self.is_lost) else {
            self.is_lost = true;
            self.ticks = 1;
            return;
        };
        let eye = match self.way {
            Some(RovingWay::Beside { .. }) if subject.is_hurt => {
                self.start(RovingShot::Travel, subject, scene, chance)
            }
            Some(way) => self.follow(way, subject, scene),
            None => {
                let shot = chance.pick(&self.definition.draws).copied();
                self.start(shot.unwrap_or(RovingShot::Still), subject, scene, chance)
            }
        };
        self.is_lost = eye.is_none();
        if let Some(eye) = eye {
            self.look = Some(RovingLook {
                eye,
                focus: self.focus,
            });
        }
    }

    /// Goes to the unit the last one aims at, or to the next one that is free.
    fn choose_unit(&mut self, subjects: &[RovingSubject]) {
        let is_free = |unit: usize| {
            let subject = subjects.get(unit);
            subject.is_some_and(|subject| subject.is_there && subject.is_free)
        };
        let target = subjects.get(self.unit).and_then(|subject| subject.target);
        if let Some((target, _)) = target {
            self.unit = target;
            if is_free(target) {
                return;
            }
        }
        let count = subjects.len().max(1);
        let last = self.unit;
        let mut others = (1..=count).map(|step| (last + step) % count);
        self.unit = others.find(|&unit| is_free(unit)).unwrap_or(last);
    }

    /// Starts a shot, and gives the place of the camera unless the unit is hidden from there.
    fn start(
        &mut self,
        shot: RovingShot,
        subject: &RovingSubject,
        scene: &RovingScene,
        chance: &mut Rng,
    ) -> Option<Vec3> {
        match shot {
            RovingShot::Still => Some(self.start_still(subject, scene, chance)),
            RovingShot::Approach => self.start_approach(subject, scene, chance),
            RovingShot::Travel => self.start_travel(subject, scene, chance),
            RovingShot::Beside if subject.is_hurt => self.start_travel(subject, scene, chance),
            RovingShot::Beside => {
                let rules = self.definition.beside;
                let way = RovingWay::Beside {
                    side: Heading::from_degrees(drawn(rules.side, chance)),
                    distance: subject.camera.end.end_distance * rules.distance,
                };
                self.ticks = rules.ticks;
                self.follow(way, subject, scene)
            }
            RovingShot::Drift => self.start_drift(subject, scene, chance),
        }
    }

    /// Goes on with a shot, and gives the place of the camera unless the unit is hidden from there.
    fn follow(&mut self, way: RovingWay, subject: &RovingSubject, scene: &RovingScene) -> Option<Vec3> {
        let rules = &self.definition;
        let (floor_height, reach) = (rules.travel.height, rules.reach);
        let (way, mut eye) = match way {
            RovingWay::Still { eye } => {
                self.focus = subject.centre;
                (way, eye)
            }
            RovingWay::Approach { offset, step } => {
                self.look_at(subject, 1.0);
                let offset = offset + step;
                (RovingWay::Approach { offset, step }, self.focus + offset)
            }
            RovingWay::Travel { eye, step } => {
                self.look_at(subject, 1.0);
                let eye = eye + step;
                let eye = eye.with_y(scene.floor_under(eye, subject) + floor_height);
                if eye.x.abs().max(eye.z.abs()) > reach {
                    return None;
                }
                (way, eye)
            }
            RovingWay::Beside { side, distance } => {
                self.look_at(subject, self.definition.low_height);
                let side = subject.facing.turned(side.degrees()).vector();
                (way, self.focus + side * distance)
            }
            RovingWay::Drift { eye, step } => {
                self.look_at(subject, self.definition.low_height);
                (way, eye + step)
            }
        };
        let is_seen = scene.sees(&mut eye, self.focus, subject, &self.definition);
        self.way = Some(match way {
            RovingWay::Still { .. } => RovingWay::Still { eye },
            RovingWay::Travel { step, .. } => RovingWay::Travel { eye, step },
            RovingWay::Drift { step, .. } => RovingWay::Drift { eye, step },
            RovingWay::Approach { .. } | RovingWay::Beside { .. } => way,
        });
        is_seen.then_some(eye)
    }

    /// Puts the camera away from the target of the unit, whatever is between them at first.
    fn start_still(&mut self, subject: &RovingSubject, scene: &RovingScene, chance: &mut Rng) -> Vec3 {
        let rules = self.definition.still;
        let distance = self.distance(rules.distance, subject, chance);
        let away = match subject.target {
            None => Heading::from_degrees(drawn(self.definition.side, chance)),
            Some((_, target)) => {
                let way = (subject.position - target).with_y(0.0);
                let away = if way.length() > SHORTEST_DISTANCE {
                    Heading::of(glam::Vec3Swizzles::xz(way))
                } else {
                    subject.facing.turned(HALF_TURN)
                };
                away.turned(drawn(rules.side, chance))
            }
        };
        let mut eye = subject.position + away.vector() * distance + Vec3::Y * rules.height;
        eye.y = eye.y.max(scene.floor_under(eye, subject));
        self.focus = subject.centre;
        self.way = Some(RovingWay::Still { eye });
        eye
    }

    /// Puts the camera far from the unit, from where it comes nearer.
    fn start_approach(
        &mut self,
        subject: &RovingSubject,
        scene: &RovingScene,
        chance: &mut Rng,
    ) -> Option<Vec3> {
        let rules = self.definition.approach;
        self.look_at(subject, 1.0);
        let distance = self.distance(rules.distance, subject, chance);
        let side = Heading::from_degrees(drawn(self.definition.side, chance));
        let end = side.turned(drawn(rules.side, chance));
        let offset = tilted(side, drawn(rules.pitch, chance)) * distance;
        let mut eye = self.focus + offset;
        if !scene.sees(&mut eye, self.focus, subject, &self.definition) {
            return None;
        }
        self.ticks = rules.ticks;
        self.way = Some(RovingWay::Approach {
            offset,
            step: (end.vector() * subject.camera.minimum_distance - offset) / rules.ticks as f32,
        });
        Some(eye)
    }

    /// Puts the camera over the floor on one side of the unit, from where it goes to another side.
    fn start_travel(
        &mut self,
        subject: &RovingSubject,
        scene: &RovingScene,
        chance: &mut Rng,
    ) -> Option<Vec3> {
        let rules = self.definition.travel;
        self.look_at(subject, 1.0);
        let distance = self.distance(rules.distance, subject, chance);
        let side = Heading::from_degrees(drawn(self.definition.side, chance));
        let end = side.turned(drawn(rules.side, chance));
        let step = (end.vector() - side.vector()) * distance / self.ticks as f32;
        let mut eye = (subject.position + side.vector() * distance).with_y(0.0);
        eye.y = scene.floor_under(eye, subject) + rules.height;
        let is_seen = scene.sees(&mut eye, self.focus, subject, &self.definition);
        self.way = Some(RovingWay::Travel { eye, step });
        is_seen.then_some(eye)
    }

    /// Puts the camera over the unit, where it sometimes goes to the other side.
    fn start_drift(
        &mut self,
        subject: &RovingSubject,
        scene: &RovingScene,
        chance: &mut Rng,
    ) -> Option<Vec3> {
        let rules = self.definition.drift;
        self.look_at(subject, self.definition.low_height);
        let distance = self.distance(rules.distance, subject, chance);
        let side = Heading::from_degrees(drawn(self.definition.side, chance));
        let mut eye = self.focus + tilted(side, drawn(rules.pitch, chance)) * distance;
        if !scene.sees(&mut eye, self.focus, subject, &self.definition) {
            return None;
        }
        self.ticks = rules.ticks;
        let turn = if chance.bool() { rules.turn } else { -rules.turn };
        let speed = if chance.bool() { rules.speed } else { 0.0 };
        self.way = Some(RovingWay::Drift {
            eye,
            step: side.turned(turn).vector() * speed,
        });
        Some(eye)
    }

    /// Turns to the unit, `share` lowering what the camera looks at.
    fn look_at(&mut self, subject: &RovingSubject, share: f32) {
        let follow = self.definition.height_follow;
        let height = subject.camera.height * subject.size;
        self.height += (height - self.height) * follow;
        self.height *= share;
        let height = subject.position.y + self.height;
        self.focus = subject
            .position
            .with_y(self.focus.y + (height - self.focus.y) * follow);
    }

    fn distance(&self, order: ShotDistance, subject: &RovingSubject, chance: &mut Rng) -> f32 {
        let is_far = order.far_chance > 0 && chance.u32(..order.far_chance) == 0;
        let share = if is_far { order.far } else { 1.0 };
        (subject.camera.maximum_distance * order.usual * share).min(self.definition.farthest)
    }
}

/// One of the angles of a list, in degrees.
fn drawn(turn: DrawnTurn, chance: &mut Rng) -> f32 {
    turn.first + turn.step * chance.u32(..turn.count.max(1)) as f32
}

/// A direction tilted around the width of the stage, which lifts it on one side only.
fn tilted(side: Heading, pitch: f32) -> Vec3 {
    Quat::from_rotation_x(-pitch.to_radians()) * side.vector()
}

#[cfg(test)]
mod tests {
    use crate::arena::{Arena, ArenaMargins, ArenaSurfaces};
    use capsule_content::definition::borg::{BorgCamera, EndView};
    use capsule_content::definition::{BesideShot, StageBounds, StillShot};
    use capsule_model::collision::CollisionMesh;

    use super::*;

    const TICKS: u32 = 10;

    fn definition(shot: RovingShot) -> RovingDefinition {
        let distance = ShotDistance {
            usual: 2.0,
            far: 1.0,
            far_chance: 0,
        };
        RovingDefinition {
            ticks: TICKS,
            draws: vec![shot],
            farthest: 5000.0,
            height_follow: 0.5,
            low_height: 1.0,
            floor_margin: 50.0,
            top_margin: 1000.0,
            side_margin: 200.0,
            reach: 5000.0,
            still: StillShot {
                distance,
                height: 200.0,
                side: DrawnTurn::default(),
            },
            beside: BesideShot {
                ticks: TICKS,
                distance: 1.0,
                side: DrawnTurn::default(),
            },
            ..RovingDefinition::default()
        }
    }

    fn subject(position: Vec3) -> RovingSubject {
        RovingSubject {
            position,
            centre: position + Vec3::Y * 50.0,
            facing: Heading::default(),
            height: 100.0,
            camera: BorgCamera {
                height: 60.0,
                minimum_distance: 200.0,
                maximum_distance: 300.0,
                lowest_target: 0.0,
                highest_target: 0.0,
                end: EndView {
                    end_distance: 250.0,
                    ..EndView::default()
                },
            },
            size: 1.0,
            target: None,
            is_there: true,
            is_free: true,
            is_hurt: false,
        }
    }

    fn arena() -> Arena {
        Arena::new(ArenaSurfaces {
            floor: CollisionMesh::default(),
            walls: CollisionMesh::default(),
            ceiling: CollisionMesh::default(),
            bounds: StageBounds {
                minimum: [-10_000.0; 3],
                maximum: [10_000.0; 3],
            },
            margins: ArenaMargins {
                units: 0.0,
                shots: 0.0,
                lowest_shot: -10_000.0,
                hanging_wall: -0.5,
            },
        })
    }

    /// Runs some ticks from the start.
    fn run(shot: RovingShot, subjects: &[RovingSubject], ticks: u32) -> RovingCamera {
        let arena = arena();
        let scene = RovingScene {
            arena: &arena,
            subjects: subjects.to_vec(),
        };
        let mut camera = RovingCamera::new(definition(shot));
        let mut chance = Rng::with_seed(1);
        for _ in 0..ticks {
            camera.advance(&scene, &mut chance);
        }
        camera
    }

    #[test]
    fn the_camera_goes_to_the_target_of_its_unit() {
        let mut subjects = [Vec3::ZERO, Vec3::X * 500.0, Vec3::Z * 500.0].map(subject);
        subjects[1].target = Some((0, Vec3::ZERO));
        assert_eq!(run(RovingShot::Still, &subjects, TICKS).unit, 1);
        assert_eq!(run(RovingShot::Still, &subjects, TICKS + 1).unit, 0);
    }

    #[test]
    fn a_unit_that_is_not_free_is_not_chosen() {
        let mut subjects = [Vec3::ZERO, Vec3::X * 500.0, Vec3::Z * 500.0].map(subject);
        subjects[1].is_free = false;
        assert_eq!(run(RovingShot::Still, &subjects, 1).unit, 2);
    }

    #[test]
    fn the_unit_is_between_the_camera_and_its_target() {
        let mut subjects = [subject(Vec3::ZERO)];
        subjects[0].target = Some((0, Vec3::X * 500.0));
        let look = run(RovingShot::Still, &subjects, 2).look.expect("a picture");
        assert!(
            look.eye.abs_diff_eq(Vec3::new(-600.0, 200.0, 0.0), 0.01),
            "{look:?}"
        );
        assert_eq!(look.focus, Vec3::Y * 50.0);
    }

    #[test]
    fn another_unit_is_shown_a_tick_after_one_has_left() {
        let arena = arena();
        let mut scene = RovingScene {
            arena: &arena,
            subjects: [Vec3::ZERO, Vec3::X * 500.0].map(subject).to_vec(),
        };
        let mut camera = RovingCamera::new(definition(RovingShot::Still));
        let mut chance = Rng::with_seed(1);
        assert_eq!(camera.subject(), None);
        camera.advance(&scene, &mut chance);
        assert_eq!(camera.subject(), Some(1));
        let look = camera.look();
        scene.subjects[1].is_there = false;
        camera.advance(&scene, &mut chance);
        assert_eq!(camera.subject(), None);
        assert_eq!((camera.unit, camera.look()), (1, look.clone()));
        camera.advance(&scene, &mut chance);
        assert_eq!(camera.unit, 0);
        assert_eq!(camera.subject(), Some(0));
        assert_ne!(camera.look(), look);
    }

    #[test]
    fn a_unit_that_is_hit_is_not_seen_from_the_front() {
        let mut subjects = [subject(Vec3::ZERO)];
        let camera = run(RovingShot::Beside, &subjects, 1);
        assert!(matches!(camera.way, Some(RovingWay::Beside { .. })));
        subjects[0].is_hurt = true;
        let camera = run(RovingShot::Beside, &subjects, 1);
        assert!(matches!(camera.way, Some(RovingWay::Travel { .. })));
    }
}
