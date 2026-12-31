use capsule_model::skeleton::Joint;
use glam::{Affine3A, Vec3};
use rhai::{Dynamic, Map};

/// Where a joint holds a part, in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartPlace {
    /// Position of the part.
    pub place: Vec3,
    /// Angles of the part around X, Y and Z, in degrees.
    pub rotation: Vec3,
    /// Position of the joint.
    pub joint_place: Vec3,
    /// Way the Y axis of the joint points.
    pub joint_up: Vec3,
}

impl PartPlace {
    /// The place that the transforms of a part and of its joint give.
    pub(crate) fn new(part: &Affine3A, joint: &Affine3A) -> Self {
        let (_, rotation, place) = part.to_scale_rotation_translation();
        Self {
            place,
            rotation: Joint::angles(rotation).map(f32::to_degrees),
            joint_place: joint.translation.into(),
            joint_up: joint.matrix3.y_axis.normalize_or_zero().into(),
        }
    }

    /// What the scripts read.
    pub(super) fn to_dynamic(self) -> Dynamic {
        let rotation = self.rotation.to_array().map(Dynamic::from).to_vec();
        let joint = [
            ("place", Dynamic::from(self.joint_place)),
            ("up", Dynamic::from(self.joint_up)),
        ];
        map([
            ("place", Dynamic::from(self.place)),
            ("rotation", Dynamic::from_array(rotation)),
            ("joint", map(joint)),
        ])
    }
}

/// Named values as the scripts read them.
fn map<const COUNT: usize>(values: [(&str, Dynamic); COUNT]) -> Dynamic {
    let values = values.into_iter().map(|(name, value)| (name.into(), value));
    values.collect::<Map>().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_angles_make_the_same_transform_again() {
        let angles = Vec3::new(20.0, -50.0, 10.0);
        let transform = Joint::transform(Vec3::X, angles.map(f32::to_radians), Vec3::splat(2.0));
        let place = PartPlace::new(&transform, &Affine3A::from_scale(Vec3::splat(3.0)));
        assert_eq!((place.place, place.joint_up), (Vec3::X, Vec3::Y));
        assert!(place.rotation.abs_diff_eq(angles, 0.001), "{place:?}");
    }
}
