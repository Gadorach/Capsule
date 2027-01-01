use capsule_content::definition::borg::combat::{
    AimedJoint, HeadLook, JointAxis, JointLift, JointRest, TurnOrigin,
};
use capsule_model::skeleton::JointTurn;
use glam::{Affine3A, Mat3A, Quat, Vec3, Vec3A};

use super::UnitPose;

/// Share of its turn a joint keeps at each tick when it has nothing to aim at.
const IDLE_RETURN: f32 = 0.96;
/// Smallest turn that counts, in degrees: directions have 65536 steps.
const PRECISION: f32 = 360.0 / 65536.0;
/// Limits of a joint that turns all around, in degrees.
const ALL_AROUND: [f32; 2] = [-180.0, 180.0];
const FULL_TURN: f32 = 360.0;
const HALF_TURN: f32 = 180.0;

/// How far a joint has turned from what the clips play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GunTurn {
    /// Turn to the left, in degrees.
    pub yaw: f32,
    /// Tilt downwards, in degrees.
    pub pitch: f32,
    /// Axis of the joint the turn to the left is made around.
    pub upright_axis: JointAxis,
    /// Axis of the joint the tilt is made around.
    pub tilt_axis: JointAxis,
}

impl Default for GunTurn {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            upright_axis: JointAxis::Y,
            tilt_axis: JointAxis::X,
        }
    }
}

impl GunTurn {
    /// The way of a direction, in degrees, `z` being straight ahead, for a joint that tilts first.
    fn over(way: Vec3A) -> Self {
        let raised = libm::hypotf(way.y, way.z);
        Self {
            yaw: libm::atan2f(way.x, raised).to_degrees(),
            pitch: -libm::atan2f(way.y, way.z).to_degrees(),
            ..Self::default()
        }
    }

    /// The way of a direction, in degrees, `z` being straight ahead.
    fn of(way: Vec3A) -> Self {
        let across = libm::hypotf(way.x, way.z);
        Self {
            yaw: libm::atan2f(way.x, way.z).to_degrees(),
            pitch: -libm::atan2f(way.y, across).to_degrees(),
            ..Self::default()
        }
    }

    /// The same turn in whole steps of a direction.
    fn in_steps(self) -> Self {
        Self {
            yaw: in_steps(self.yaw),
            pitch: in_steps(self.pitch),
            ..self
        }
    }

    /// The way a joint points and the one of a target, seen from its place along the axes of its holder.
    fn seen_ways(
        target: Vec3,
        (joint, holder): (usize, usize),
        pose: &UnitPose,
        measure: fn(Vec3A) -> Self,
    ) -> (Self, Self) {
        let muzzle = pose.joint(Some(joint));
        let frame = Affine3A {
            matrix3: pose.joint(Some(holder)).matrix3,
            translation: muzzle.translation,
        }
        .inverse();
        (
            measure(frame.transform_vector3a(muzzle.matrix3.z_axis)),
            measure(frame.transform_point3a(target.into())),
        )
    }

    /// The present turn of a joint and the one that points it at a target.
    fn present_and_wanted(self, target: Vec3, joint: &AimedJoint, pose: &UnitPose) -> (Self, Self) {
        let muzzle = pose.joint(Some(joint.joint));
        let holder = pose.joint(Some(joint.holder)).matrix3;
        match joint.measured_from {
            TurnOrigin::Muzzle => {
                let measure = if joint.turns_over { Self::over } else { Self::of };
                let (present, wanted) = Self::seen_ways(target, (joint.joint, joint.holder), pose, measure);
                (present.in_steps(), wanted.in_steps())
            }
            TurnOrigin::Body => {
                let target = pose.placement.inverse().transform_point3a(target.into());
                (self, Self::of(target))
            }
            TurnOrigin::Holder => {
                let ahead = Self::of(holder * Vec3A::from(joint.ahead_axis.direction()));
                let way = Self::of(Vec3A::from(target) - muzzle.translation);
                let wanted = Self {
                    yaw: shortest(way.yaw - ahead.yaw),
                    pitch: way.pitch - ahead.pitch,
                    ..self
                };
                (self, wanted)
            }
            TurnOrigin::Arm | TurnOrigin::Ground => {
                let way = Vec3A::from(target) - pose.joint(Some(joint.holder)).translation;
                let wanted = Self {
                    pitch: Self::of(way).pitch - self.own_pitch(joint, pose),
                    ..self
                };
                (self, wanted)
            }
        }
    }

    /// How far below the ground an arm points along its axis that points ahead, in degrees, without its turn.
    fn own_pitch(self, joint: &AimedJoint, pose: &UnitPose) -> f32 {
        if joint.measured_from != TurnOrigin::Arm {
            return 0.0;
        }
        let turned_back = Mat3A::from_quat(self.of_joint(joint.joint).rotation.inverse());
        let untilted = pose.joint(Some(joint.joint)).matrix3 * turned_back;
        Self::of(untilted * Vec3A::from(joint.ahead_axis.direction())).pitch
    }

    /// The turn a tick later towards a target, and whether it cannot get closer.
    pub(crate) fn towards(self, target: Vec3, joint: &AimedJoint, pose: &UnitPose) -> (Self, bool) {
        let (present, wanted) = self.present_and_wanted(target, joint, pose);
        let is_out_of_reach = joint.reach.is_some_and(|reach| wanted.yaw.abs() >= reach);
        let mut yaw = if is_out_of_reach {
            self.yaw * IDLE_RETURN - present.yaw
        } else {
            within(wanted.yaw, joint.yaw) - present.yaw
        };
        if joint.yaw == ALL_AROUND {
            yaw = shortest(yaw);
        }
        let (way, yaw) = (yaw, step(yaw, joint));
        let mut pitch = within(wanted.pitch, joint.pitch) - present.pitch;
        if joint.pitch == ALL_AROUND {
            pitch = shortest(pitch);
        }
        let (climb, pitch) = (pitch, step(pitch, joint));
        // A joint that points by itself is there once it no longer turns, the others as soon as they end their turn.
        let left = if joint.measured_from == TurnOrigin::Muzzle {
            [yaw, pitch]
        } else {
            [way - yaw, climb - pitch]
        };
        let turn = Self {
            yaw: self.yaw + yaw,
            pitch: self.pitch + pitch,
            upright_axis: joint.upright_axis,
            tilt_axis: joint.tilt_axis,
        };
        (turn, left.into_iter().all(|left| left.abs() < PRECISION))
    }

    /// The turn a tick later of a head that looks at a target, covering a share of the way that is left.
    pub(crate) fn looking_at(
        self,
        target: Vec3,
        head: usize,
        look: &HeadLook,
        share: f32,
        pose: &UnitPose,
    ) -> Self {
        let (present, seen) = Self::seen_ways(target, (head, look.holder), pose, Self::of);
        Self {
            yaw: self.yaw + (look.yaw.turn_for(seen.yaw) - present.yaw) * share,
            pitch: self.pitch + (look.pitch.turn_for(seen.pitch) - present.pitch) * share,
            ..self
        }
    }

    /// The turn a tick later of a joint lifted to an angle above the ground, in degrees, and whether it is there.
    pub(crate) fn lifted(
        self,
        angle: f32,
        joint: &AimedJoint,
        lift: &JointLift,
        pose: &UnitPose,
    ) -> (Self, bool) {
        let wanted = within(-angle - self.own_pitch(joint, pose), joint.pitch);
        let way = wanted - self.pitch;
        let is_there = way.abs() <= lift.last_turn.max(PRECISION);
        let turn = Self {
            pitch: if is_there {
                wanted
            } else {
                self.pitch + step(way, joint)
            },
            upright_axis: joint.upright_axis,
            tilt_axis: joint.tilt_axis,
            ..self
        };
        (turn, is_there)
    }

    /// The turn a tick later of a joint that goes to the tilt it has when nothing uses it.
    pub(crate) fn rested(self, rest: &JointRest) -> Self {
        let way = rest.pitch - self.pitch;
        Self {
            pitch: self.pitch + way.clamp(-rest.turn, rest.turn),
            ..self
        }
    }

    /// The turn a tick later without target.
    pub(crate) fn without_target(self) -> Self {
        self.reduced(IDLE_RETURN)
    }

    /// The turn when only a share of it is left.
    pub(crate) fn reduced(self, share: f32) -> Self {
        Self {
            yaw: self.yaw * share,
            pitch: self.pitch * share,
            ..self
        }
    }

    /// Whether the joint is where the clips put it.
    pub(crate) fn is_over(self) -> bool {
        self.yaw.abs().max(self.pitch.abs()) < PRECISION
    }

    /// The turn of the joint in a slot.
    pub(crate) fn of_joint(self, slot: usize) -> JointTurn {
        let sideways = Quat::from_axis_angle(self.upright_axis.direction().into(), self.yaw.to_radians());
        let downwards = Quat::from_axis_angle(self.tilt_axis.direction().into(), self.pitch.to_radians());
        JointTurn {
            slot,
            rotation: capsule_model::skeleton::compose(sideways, downwards),
            is_around_holder: false,
        }
    }
}

/// The same turn by the shortest way, in degrees.
fn shortest(turn: f32) -> f32 {
    (turn + HALF_TURN).rem_euclid(FULL_TURN) - HALF_TURN
}

/// What a joint covers in a tick of the way that is left, in whole steps of a direction.
fn step(way: f32, joint: &AimedJoint) -> f32 {
    let limit = joint.largest_turn.unwrap_or(FULL_TURN);
    in_steps((way * joint.speed).clamp(-limit, limit))
}

/// What an angle in degrees has of whole steps of a direction.
fn in_steps(angle: f32) -> f32 {
    (angle / PRECISION).trunc() * PRECISION
}

fn within(angle: f32, [lowest, highest]: [f32; 2]) -> f32 {
    angle.clamp(lowest.min(highest), highest.max(lowest))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn joint(yaw: [f32; 2], pitch: [f32; 2]) -> AimedJoint {
        AimedJoint {
            joint: 0,
            holder: 0,
            yaw,
            pitch,
            speed: 1.0,
            largest_turn: None,
            kept_turn: 0.9,
            kept_in: BTreeMap::new(),
            mirrored: None,
            upright_axis: JointAxis::Y,
            tilt_axis: JointAxis::X,
            measured_from: TurnOrigin::Muzzle,
            ahead_axis: JointAxis::Z,
            turns_over: false,
            is_secondary: false,
            reach: None,
            is_reset: true,
            is_remembered: false,
            lift: None,
            rest: None,
            followers: Vec::new(),
            followers_share: 1.0,
        }
    }

    #[test]
    fn a_joint_turns_to_its_target_within_its_limits() {
        let pose = UnitPose::default();
        let target = Vec3::new(1.0, -1.0, 0.0);
        let (turn, is_aimed) =
            GunTurn::default().towards(target, &joint([-90.0, 90.0], [-10.0, 10.0]), &pose);
        assert!((turn.yaw - 90.0).abs() < 1e-3 && !is_aimed, "{turn:?}");
        assert!((turn.pitch - 10.0).abs() < PRECISION, "{turn:?}");
    }

    #[test]
    fn a_joint_that_turns_over_tilts_all_the_way_to_what_is_behind_its_unit() {
        let mut joint = joint([0.0; 2], [-180.0, 180.0]);
        joint.turns_over = true;
        let target = Vec3::new(1.0, 1.0, -1.0);
        let (turn, is_aimed) = GunTurn::default().towards(target, &joint, &UnitPose::default());
        assert!((turn.pitch + 135.0).abs() < 1e-3 && !is_aimed, "{turn:?}");
        assert!(turn.yaw.abs() < 1e-3, "{turn:?}");
    }

    #[test]
    fn an_angle_only_counts_by_its_whole_steps() {
        let turn = GunTurn {
            yaw: 2.5 * PRECISION,
            pitch: -2.5 * PRECISION,
            ..GunTurn::default()
        };
        let turn = turn.in_steps();
        assert!((turn.yaw - 2.0 * PRECISION).abs() < 1e-6, "{turn:?}");
        assert!((turn.pitch + 2.0 * PRECISION).abs() < 1e-6, "{turn:?}");
    }

    #[test]
    fn a_joint_does_not_turn_faster_than_its_limit() {
        let mut joint = joint([-90.0, 90.0], [0.0; 2]);
        joint.largest_turn = Some(5.625);
        let (turn, is_aimed) = GunTurn::default().towards(Vec3::NEG_X, &joint, &UnitPose::default());
        assert!((turn.yaw + 5.625).abs() < 1e-3 && !is_aimed, "{turn:?}");
    }

    #[test]
    fn a_joint_that_lies_on_its_back_turns_as_the_front_of_its_unit() {
        let mut joint = joint([-180.0, 180.0], [-45.0, 45.0]);
        joint.upright_axis = JointAxis::Z;
        joint.measured_from = TurnOrigin::Body;
        joint.largest_turn = Some(45.0);
        let pose = UnitPose::default();
        let (turn, is_aimed) = GunTurn::default().towards(Vec3::X, &joint, &pose);
        assert!((turn.yaw - 45.0).abs() < 1e-3 && !is_aimed, "{turn:?}");
        let ahead = turn.of_joint(0).rotation * Vec3::X;
        assert!(ahead.y > 0.0 && ahead.z.abs() < 1e-5, "{ahead}");
        // It is aimed as soon as its turn ends.
        let (turn, is_aimed) = turn.towards(Vec3::X, &joint, &pose);
        assert!((turn.yaw - 90.0).abs() < 1e-3 && is_aimed, "{turn:?}");
    }

    #[test]
    fn a_joint_measured_from_its_holder_turns_as_far_as_the_target_is_from_there() {
        let mut joint = joint([0.0, 45.0], [0.0; 2]);
        joint.measured_from = TurnOrigin::Holder;
        joint.ahead_axis = JointAxis::MinusZ;
        let pose = UnitPose::default();
        let turned = |joint: &AimedJoint, target| GunTurn::default().towards(target, joint, &pose).0.yaw;
        assert!((turned(&joint, Vec3::new(-1.0, 0.0, -2.0)) - 26.565).abs() < 1e-2);
        assert!((turned(&joint, Vec3::new(-2.0, 0.0, -1.0)) - 45.0).abs() < 1e-3);
        joint.reach = Some(60.0);
        assert!(turned(&joint, Vec3::new(-2.0, 0.0, -1.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn a_lifted_joint_covers_the_end_of_its_way_at_once() {
        let mut joint = joint([0.0; 2], [-80.0, 30.0]);
        joint.largest_turn = Some(2.8125);
        let lift = JointLift {
            projectile: None,
            last_turn: 3.0,
        };
        let mut turn = GunTurn::default();
        let mut turned = Vec::new();
        for _ in 0..4 {
            let is_there;
            (turn, is_there) = turn.lifted(8.5, &joint, &lift, &UnitPose::default());
            turned.push((turn.pitch, is_there));
        }
        assert_eq!(
            turned,
            [(-2.8125, false), (-5.625, false), (-8.5, true), (-8.5, true)]
        );
        let (turn, _) = turn.lifted(-90.0, &joint, &lift, &UnitPose::default());
        assert!((turn.pitch + 5.6875).abs() < 1e-5);
    }

    #[test]
    fn an_arm_is_raised_from_the_height_it_points_at() {
        let mut joint = joint([0.0; 2], [-90.0, 90.0]);
        joint.ahead_axis = JointAxis::MinusX;
        joint.tilt_axis = JointAxis::MinusY;
        let pose = UnitPose {
            placement: Affine3A::from_rotation_z(30.0_f32.to_radians()),
            ..UnitPose::default()
        };
        let target = Vec3::new(-1.0, 1.0, 0.0);
        let raised = |joint: &AimedJoint| GunTurn::default().towards(target, joint, &pose).0.pitch;
        joint.measured_from = TurnOrigin::Ground;
        assert!((raised(&joint) + 45.0).abs() < PRECISION);
        joint.measured_from = TurnOrigin::Arm;
        assert!((raised(&joint) + 75.0).abs() < PRECISION);
        joint.mirrored = Some(3);
        let other = joint.on_other_side().expect("the other arm");
        assert_eq!(
            (other.joint, other.mirrored, other.tilt_axis),
            (3, Some(0), JointAxis::Y)
        );
    }

    #[test]
    fn a_free_joint_goes_to_the_tilt_it_rests_at() {
        let rest = JointRest {
            pitch: -10.0,
            turn: 6.0,
            held_in: Vec::new(),
        };
        let turn = GunTurn::default().rested(&rest);
        assert_eq!((turn.pitch, turn.rested(&rest).pitch), (-6.0, -10.0));
    }

    #[test]
    fn a_joint_without_way_to_go_is_aimed() {
        let (turn, is_aimed) =
            GunTurn::default().towards(Vec3::X, &joint([0.0; 2], [0.0; 2]), &UnitPose::default());
        assert!(is_aimed && turn.is_over());
    }

    #[test]
    fn a_turn_points_ahead_of_the_joint_to_the_target() {
        let turn = GunTurn::of(Vec3A::new(1.0, -1.0, 1.0));
        let ahead = turn.of_joint(0).rotation * Vec3::Z;
        assert!(ahead.abs_diff_eq(Vec3::new(1.0, -1.0, 1.0).normalize(), 1e-5));
    }

    #[test]
    fn a_free_joint_comes_back() {
        let mut turn = GunTurn {
            yaw: 90.0,
            pitch: -45.0,
            ..GunTurn::default()
        };
        for _ in 0..150 {
            turn = turn.reduced(0.9);
        }
        assert!(turn.is_over());
    }
}
