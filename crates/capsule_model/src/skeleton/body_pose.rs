use glam::{Affine3A, Mat3A, Vec3, Vec3A};

use super::pose::local_transform;
use super::{Limb, PoseRequest, Skeleton};

/// Part of a model that is its body.
const BODY_PART: usize = 0;
/// Side the first bone of a limb turns to as the limb bends, its second one turning to the other.
const FIRST_BONE_SIDE: f32 = -1.0;

/// The transform of every joint of a body, relative to the model, before the parts it holds have their places.
#[derive(Debug, Clone)]
pub struct BodyPose<'a> {
    skeleton: &'a Skeleton,
    joints: Vec<Affine3A>,
}

impl<'a> BodyPose<'a> {
    /// What its joints play.
    #[must_use]
    pub fn new(request: &PoseRequest<'a>) -> Self {
        let skeleton = request.skeleton;
        let body = skeleton.joints.iter();
        let body = body.take_while(|joint| joint.part == BODY_PART);
        let mut joints: Vec<Affine3A> = Vec::with_capacity(skeleton.joints.len());
        for (index, joint) in body.enumerate() {
            let local = local_transform(request, index, joint);
            joints.push(joint.parent.map_or(local, |parent| joints[parent] * local));
        }
        Self { skeleton, joints }
    }

    pub(super) fn into_joints(self) -> Vec<Affine3A> {
        self.joints
    }

    /// Transform of the joint in a slot.
    #[must_use]
    pub fn in_slot(&self, slot: usize) -> Option<Affine3A> {
        self.joints.get(self.skeleton.joint_in(slot)?).copied()
    }

    /// Moves the joint in a slot along the axes of the one it follows, with all that follows it.
    pub fn shift(&mut self, slot: usize, movement: Vec3) {
        let Some(joint) = self.skeleton.joint_in(slot) else {
            return;
        };
        let parent = self.skeleton.joints[joint].parent;
        let movement = parent.map_or(movement, |parent| self.joints[parent].transform_vector3(movement));
        self.carry(joint, Affine3A::from_translation(movement));
    }

    /// Bends a limb so that it ends at a place, or as close to it as it can.
    ///
    /// `longest` is how far it can stretch, as a share of the length of its bones.
    pub fn reach(&mut self, limb: Limb, target: Vec3, longest: f32) {
        let joints = [limb.start, limb.hinge, limb.end].map(|slot| self.skeleton.joint_in(slot));
        let [Some(first), Some(second), Some(last)] = joints else {
            return;
        };
        let [start, hinge, end] = [first, second, last].map(|joint| self.joints[joint]);
        let upper = start.translation.distance(hinge.translation);
        let lower = hinge.translation.distance(end.translation);
        let way = Vec3A::from(target) - start.translation;
        let distance = way.length().min((upper + lower) * longest);
        let Some(straight) = upright(&start, -way) else {
            return;
        };
        if upper * lower * distance <= 0.0 {
            return;
        }
        let [of_upper, of_lower, of_distance] = [upper, lower, distance].map(|length| length * length);
        let at_start = (of_distance + of_upper - of_lower) / (2.0 * distance * upper);
        let at_hinge = (of_distance - of_upper - of_lower) / (2.0 * upper * lower);
        let place = start.inverse().transform_point3a(hinge.translation);
        let start = straight * bend(at_start, FIRST_BONE_SIDE);
        let hinge = start * Affine3A::from_translation(place.into()) * bend(at_hinge, -FIRST_BONE_SIDE);
        self.place(first, start);
        self.place(second, hinge);
    }

    /// Makes the Y axis of the joint in a slot go along a direction, with all that follows it.
    pub fn stand(&mut self, slot: usize, up: Vec3) {
        let joint = self.skeleton.joint_in(slot);
        let standing = joint.and_then(|joint| Some((joint, upright(&self.joints[joint], up.into())?)));
        if let Some((joint, standing)) = standing {
            self.place(joint, standing);
        }
    }

    fn place(&mut self, joint: usize, transform: Affine3A) {
        self.carry(joint, transform * self.joints[joint].inverse());
    }

    /// Moves a joint with all that follows it.
    fn carry(&mut self, joint: usize, movement: Affine3A) {
        let mut follows = vec![false; self.joints.len()];
        for (index, transform) in self.joints.iter_mut().enumerate().skip(joint) {
            let parent = self.skeleton.joints[index].parent;
            follows[index] = index == joint || parent.is_some_and(|parent| follows[parent]);
            if follows[index] {
                *transform = movement * *transform;
            }
        }
    }
}

/// A joint in its place and as large as it is, its Y axis along a direction and its Z axis as close as it can to where
/// it was, unless the direction has no length.
fn upright(joint: &Affine3A, up: Vec3A) -> Option<Affine3A> {
    let axes = joint.matrix3;
    let up = up.try_normalize()?;
    let ahead = up.cross(axes.z_axis).try_normalize().map(|side| side.cross(up));
    let ahead = ahead.or_else(|| axes.x_axis.cross(up).try_normalize())?;
    Some(Affine3A {
        matrix3: Mat3A::from_cols(
            up.cross(ahead) * axes.x_axis.length(),
            up * axes.y_axis.length(),
            ahead * axes.z_axis.length(),
        ),
        translation: joint.translation,
    })
}

/// A turn around the X axis, from the cosine of its angle and the sign of its sine.
fn bend(cosine: f32, side: f32) -> Affine3A {
    let cosine = cosine.clamp(-1.0, 1.0);
    let sine = side * (1.0 - cosine * cosine).sqrt();
    Affine3A::from_mat3(glam::Mat3::from_cols(
        Vec3::X,
        Vec3::new(0.0, cosine, sine),
        Vec3::new(0.0, -sine, cosine),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skeleton::Joint;

    /// The slots of the hips, of the joints of a leg, and of a toe.
    const HIPS: usize = 1;
    const LEG: Limb = Limb {
        start: 14,
        hinge: 15,
        end: 16,
    };
    const TOE: usize = 17;
    const LONGEST: f32 = 0.999;

    /// A body whose leg, 40 then 30 long, goes straight down from hips at 100.
    fn skeleton() -> Skeleton {
        let joint = |parent, translation| Joint {
            parent,
            part: BODY_PART,
            translation,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        Skeleton {
            joints: vec![
                joint(None, Vec3::ZERO),
                joint(Some(0), Vec3::Y * 100.0),
                joint(Some(1), Vec3::ZERO),
                joint(Some(2), Vec3::Y * -40.0),
                joint(Some(3), Vec3::Y * -30.0),
                joint(Some(4), Vec3::Z * 5.0),
            ],
            slots: vec![0, HIPS, LEG.start, LEG.hinge, LEG.end, TOE],
        }
    }

    fn body(skeleton: &Skeleton) -> BodyPose<'_> {
        BodyPose::new(&PoseRequest {
            skeleton,
            layers: &[],
            attachments: &[],
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: true,
        })
    }

    fn place(body: &BodyPose, slot: usize) -> Vec3 {
        body.in_slot(slot).expect("a joint").translation.into()
    }

    #[test]
    fn a_leg_ends_where_it_should_and_its_knee_goes_ahead() {
        let skeleton = skeleton();
        let mut body = body(&skeleton);
        let target = Vec3::new(0.0, 50.0, 10.0);
        body.reach(LEG, target, LONGEST);
        assert!(place(&body, LEG.end).abs_diff_eq(target, 1e-3));
        let knee = place(&body, LEG.hinge);
        assert!((knee.distance(place(&body, LEG.start)) - 40.0).abs() < 1e-3);
        assert!((knee.distance(target) - 30.0).abs() < 1e-3);
        assert!(knee.z > target.z, "{knee}");
    }

    #[test]
    fn a_leg_that_is_too_short_is_almost_straight() {
        let skeleton = skeleton();
        let mut body = body(&skeleton);
        body.reach(LEG, Vec3::Y * -50.0, LONGEST);
        let end = place(&body, LEG.end);
        assert!((end.y - (100.0 - 70.0 * LONGEST)).abs() < 1e-3, "{end}");
    }

    #[test]
    fn what_follows_a_joint_goes_with_it() {
        let skeleton = skeleton();
        let mut body = body(&skeleton);
        body.shift(HIPS, Vec3::Y * -10.0);
        assert_eq!(place(&body, LEG.end), Vec3::Y * 20.0);
        assert_eq!(place(&body, 0), Vec3::ZERO);
        // The foot stands on a slope that goes up ahead.
        body.stand(LEG.end, Vec3::new(0.0, 4.0, -3.0));
        assert_eq!(place(&body, LEG.end), Vec3::Y * 20.0);
        assert!(place(&body, TOE).abs_diff_eq(Vec3::new(0.0, 23.0, 4.0), 1e-4));
    }
}
